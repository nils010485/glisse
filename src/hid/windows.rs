use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use hidapi::{BusType, DeviceInfo, HidApi};
use sha2::{Digest, Sha256};
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Get_Device_Interface_PropertyW, CM_Locate_DevNodeW, CR_SUCCESS,
    MAX_DEVICE_ID_LEN,
};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{
    HIDD_ATTRIBUTES, HIDP_CAPS, HIDP_REPORT_TYPE, HIDP_STATUS_SUCCESS, HidD_FreePreparsedData,
    HidD_GetAttributes, HidD_GetPreparsedData, HidP_GetCaps, HidP_InitializeReportForID,
    HidP_Input, HidP_Output, PHIDP_PREPARSED_DATA,
};
use windows_sys::Win32::Devices::Properties::{
    DEVPKEY_Device_InstanceId, DEVPKEY_Device_LastArrivalDate, DEVPROP_TYPE_FILETIME,
    DEVPROP_TYPE_STRING,
};
use windows_sys::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, ERROR_IO_INCOMPLETE, ERROR_IO_PENDING, ERROR_OPERATION_ABORTED,
    GetLastError, WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_OVERLAPPED, ReadFile, WriteFile};
use windows_sys::Win32::System::IO::{
    CancelIoEx, GetOverlappedResult, GetOverlappedResultEx, OVERLAPPED,
};
use windows_sys::Win32::System::Threading::CreateMutexW;

use super::{Buffer, Device, Frame, Reports, collection};
use crate::i18n::tr;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Identity {
    serial: Option<String>,
    release: u16,
    arrival: Option<u64>,
}

// A collection path can be reused after unplugging a receiver with no serial number.
fn last_arrival(path: &Path) -> Option<u64> {
    let path: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut id = [0u16; MAX_DEVICE_ID_LEN as usize];
    let mut kind = 0;
    let mut size = size_of_val(&id) as u32;
    let mut node = 0;
    let mut arrival = 0u64;
    // The configuration manager writes byte counts, including the instance ID terminator.
    unsafe {
        if CM_Get_Device_Interface_PropertyW(
            path.as_ptr(),
            &DEVPKEY_Device_InstanceId,
            &mut kind,
            id.as_mut_ptr().cast(),
            &mut size,
            0,
        ) != CR_SUCCESS
            || kind != DEVPROP_TYPE_STRING
            || !id.contains(&0)
            || CM_Locate_DevNodeW(&mut node, id.as_ptr(), 0) != CR_SUCCESS
        {
            return None;
        }
        size = size_of_val(&arrival) as u32;
        let result = CM_Get_DevNode_PropertyW(
            node,
            &DEVPKEY_Device_LastArrivalDate,
            &mut kind,
            (&raw mut arrival).cast(),
            &mut size,
            0,
        );
        (result == CR_SUCCESS && kind == DEVPROP_TYPE_FILETIME && size == 8).then_some(arrival)
    }
}

fn candidate(info: &DeviceInfo) -> Option<Device> {
    let (usb, wireless) = collection::identify_usb(info.vendor_id(), info.product_id())?;
    if !collection::windows_collection(
        matches!(info.bus_type(), BusType::Usb),
        info.interface_number(),
        info.usage_page(),
        info.usage(),
    ) {
        return None;
    }
    let path = PathBuf::from(info.path().to_str().ok()?);
    let identity = Identity {
        serial: info.serial_number().map(str::to_owned),
        release: info.release_number(),
        arrival: last_arrival(&path),
    };
    Some(Device {
        path,
        wireless,
        usb,
        identity,
    })
}

fn candidates() -> Result<Vec<Device>> {
    let api = HidApi::new().context(tr("Interfaces HID Windows indisponibles"))?;
    Ok(api.device_list().filter_map(candidate).collect())
}

struct Preparsed(PHIDP_PREPARSED_DATA);

impl Drop for Preparsed {
    fn drop(&mut self) {
        unsafe { HidD_FreePreparsedData(self.0) };
    }
}

impl Preparsed {
    // ATK's 81 00 / 91 00 arrays can appear as button or value caps. The HID parser
    // verifies the ID for either representation in a local buffer, without device I/O.
    fn has_id(&self, kind: HIDP_REPORT_TYPE, id: u8) -> bool {
        let mut report = Frame::default();
        let status = unsafe {
            HidP_InitializeReportForID(kind, id, self.0, report.as_mut_ptr(), report.len() as u32)
        };
        status == HIDP_STATUS_SUCCESS
    }
}

// Windows exposes parsed capabilities per top-level collection, not the USB descriptor bytes.
fn configuration_port(file: &File, device: &Device) -> bool {
    let handle = file.as_raw_handle();
    let mut attrs = HIDD_ATTRIBUTES {
        Size: size_of::<HIDD_ATTRIBUTES>() as u32,
        ..Default::default()
    };
    let mut data = 0;
    if !unsafe { HidD_GetAttributes(handle, &mut attrs) }
        || collection::identify_usb(attrs.VendorID, attrs.ProductID)
            != Some((device.usb, device.wireless))
        || attrs.VersionNumber != device.identity.release
        || !unsafe { HidD_GetPreparsedData(handle, &mut data) }
        || data == 0
    {
        return false;
    }
    let data = Preparsed(data);
    let mut caps = HIDP_CAPS::default();
    let status = unsafe { HidP_GetCaps(data.0, &mut caps) };
    status == HIDP_STATUS_SUCCESS
        && collection::configuration_usage(caps.UsagePage, caps.Usage)
        && collection::windows_report(
            caps.InputReportByteLength,
            caps.NumberInputButtonCaps,
            caps.NumberInputValueCaps,
            |id| data.has_id(HidP_Input, id),
        )
        && collection::windows_report(
            caps.OutputReportByteLength,
            caps.NumberOutputButtonCaps,
            caps.NumberOutputValueCaps,
            |id| data.has_id(HidP_Output, id),
        )
}

pub(super) fn detect() -> Result<Vec<Device>> {
    let mut devices = candidates()?;
    // Metadata-only opens must also work during a pairing session on the same receiver.
    devices.retain(|device| {
        OpenOptions::new()
            .access_mode(0)
            .open(&device.path)
            .is_ok_and(|file| configuration_port(&file, device))
    });
    Ok(devices)
}

// Use the object's lifetime, not thread ownership: a second open must fail even on the same thread.
fn claim(path: &Path) -> Result<OwnedHandle> {
    let key = Sha256::digest(path.as_os_str().as_encoded_bytes().to_ascii_lowercase());
    let name: Vec<_> = format!("Global\\Glisse.HID.{key:x}\0")
        .encode_utf16()
        .collect();
    let raw = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
    if raw.is_null() {
        return Err(io::Error::last_os_error())
            .context(tr("Impossible d’ouvrir le périphérique USB"));
    }
    let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let guard = unsafe { OwnedHandle::from_raw_handle(raw) };
    ensure!(!exists, tr("Souris déjà utilisée par une autre instance"));
    Ok(guard)
}

struct Connection {
    file: File,
    _claim: OwnedHandle,
}

pub(super) fn open(device: &Device) -> Result<impl Reports> {
    let guard = claim(&device.path)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(FILE_FLAG_OVERLAPPED)
        .open(&device.path)
        .context(tr("Impossible d’ouvrir le périphérique USB"))?;
    let current = candidates()?.into_iter().find(|d| d.path == device.path);
    device.verify(current.as_ref().filter(|d| configuration_port(&file, d)))?;
    Ok(Connection {
        file,
        _claim: guard,
    })
}

enum Transfer<'a> {
    Read(&'a mut Buffer),
    Write(&'a Frame),
}

impl Connection {
    // hidapi windows-native returns 0 on immediate WriteFile success. Get the actual
    // byte count for both completion paths, without ever retrying a command.
    fn transfer(&mut self, transfer: Transfer<'_>, timeout: Duration) -> io::Result<Option<usize>> {
        let handle = self.file.as_raw_handle();
        let len = size_of::<Frame>() as u32;
        let millis = timeout.as_millis() as u32;
        let mut bytes = 0;
        let mut operation = OVERLAPPED::default();
        let op = &raw mut operation;
        // The private handle has at most one transfer in flight and is its own wait
        // object. Complete or drain the I/O before releasing either borrowed buffer.
        unsafe {
            let started = match transfer {
                Transfer::Read(buf) => ReadFile(handle, buf.as_mut_ptr(), len, null_mut(), op),
                Transfer::Write(buf) => WriteFile(handle, buf.as_ptr(), len, null_mut(), op),
            };
            if started == 0 {
                let error = GetLastError();
                if error != ERROR_IO_PENDING {
                    return Err(io::Error::from_raw_os_error(error as i32));
                }
            }
            if GetOverlappedResultEx(handle, op, &mut bytes, millis, 0) != 0 {
                return Ok(Some(bytes as usize));
            }
            let error = GetLastError();
            // Cancellation is asynchronous. A disconnect racing a timeout is still an error.
            CancelIoEx(handle, op);
            let completed = GetOverlappedResult(handle, op, &mut bytes, 1);
            if !matches!(error, WAIT_TIMEOUT | ERROR_IO_INCOMPLETE) {
                return Err(io::Error::from_raw_os_error(error as i32));
            }
            if completed == 0 {
                let status = GetLastError();
                if status != ERROR_OPERATION_ABORTED {
                    return Err(io::Error::from_raw_os_error(status as i32));
                }
            }
            Ok(None)
        }
    }
}

impl Reports for Connection {
    fn send(&mut self, request: &Frame) -> io::Result<usize> {
        self.transfer(Transfer::Write(request), Duration::from_secs(1))?
            .ok_or_else(|| io::ErrorKind::TimedOut.into())
    }

    fn receive(&mut self, buf: &mut Buffer, timeout: Duration) -> Result<Option<usize>> {
        self.transfer(Transfer::Read(buf), timeout)
            .with_context(|| tr("Échec de la lecture USB"))
    }
}

#[test]
fn same_path_does_not_override_receiver_identity() {
    let mut device = Device::mock();
    device.identity.arrival = Some(1);
    let mut replacement = device.clone();
    replacement.identity.arrival = Some(2);
    assert!(device.verify(Some(&replacement)).is_err());
    let mut replacement = device.clone();
    replacement.identity.serial = Some("other".into());
    assert!(device.verify(Some(&replacement)).is_err());
}

#[test]
fn collection_claim_is_exclusive_until_drop() -> Result<()> {
    let name = format!("Glisse-Test-{}", std::process::id());
    let guard = claim(Path::new(&name))?;
    let alias = name.to_ascii_lowercase();
    assert!(claim(Path::new(&alias)).is_err());
    drop(guard);
    let _guard = claim(Path::new(&alias))?;
    Ok(())
}
