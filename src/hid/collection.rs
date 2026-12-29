use super::Frame;
use crate::mouse::models::{MODELS, RECEIVERS};

const PAGE: u16 = 0xff02;
const USAGE: u8 = 2;
const REPORT_ID: u8 = 8;
const REPORT_BYTES: usize = size_of::<Frame>();

pub(super) fn identify_usb(vid: u16, pid: u16) -> Option<(u32, bool)> {
    let usb = (u32::from(vid) << 16) | u32::from(pid);
    let wireless = RECEIVERS.contains(&usb);
    (wireless || MODELS.iter().any(|m| m.usb == usb)).then_some((usb, wireless))
}

#[cfg(any(unix, test))]
pub(super) fn usb_ids(id: &str) -> Option<(u16, u16)> {
    let (vid, pid) = id.strip_prefix("0003:")?.split_once(':')?;
    Some((
        u16::from_str_radix(vid, 16).ok()?,
        u16::from_str_radix(pid, 16).ok()?,
    ))
}

#[cfg(any(unix, test))]
pub(super) fn hidraw_descriptor(descriptor: &[u8]) -> bool {
    let [lo, hi] = PAGE.to_le_bytes();
    let payload = (REPORT_BYTES - 1) as u8;
    let report = [
        0x06, lo, hi, 0x09, USAGE, 0xa1, 1, 0x85, REPORT_ID, 0x15, 0, 0x26, 0xff, 0, 0x75, 8, 0x95,
        payload,
    ];
    descriptor.windows(report.len()).any(|w| w == report)
}

// Both the wired X1 and its 8K receiver use unnumbered 64-byte input/output
// reports and an 8-byte feature report on FF10:01, not the Compx collection.
#[cfg(unix)]
pub(super) const X1_DESCRIPTOR: &[u8] = &[
    0x06, 0x10, 0xff, 0x09, 0x01, 0xa1, 0x01, 0x15, 0x00, 0x26, 0xff, 0x00, 0x75, 0x08, 0x95, 0x40,
    0x09, 0xf1, 0x81, 0x02, 0x09, 0xf2, 0x91, 0x00, 0x09, 0xf3, 0x95, 0x08, 0xb1, 0x00, 0xc0,
];

#[cfg(any(windows, test))]
pub(super) fn windows_collection(usb: bool, interface: i32, page: u16, usage: u16) -> bool {
    usb && interface == 1 && configuration_usage(page, usage)
}

#[cfg(any(windows, test))]
pub(super) fn configuration_usage(page: u16, usage: u16) -> bool {
    page == PAGE && usage == u16::from(USAGE)
}

#[cfg(any(windows, test))]
pub(super) fn windows_report(
    bytes: u16,
    buttons: u16,
    values: u16,
    has_id: impl FnOnce(u8) -> bool,
) -> bool {
    usize::from(bytes) == REPORT_BYTES && (buttons != 0 || values != 0) && has_id(REPORT_ID)
}

#[test]
fn catalogue_matches_udev_and_rejects_unrelated_devices() {
    use std::collections::BTreeSet;

    let mut ids = BTreeSet::new();
    let mut allowed = BTreeSet::new();
    for model in MODELS {
        assert!(ids.insert(model.id));
        assert!(!RECEIVERS.contains(&model.usb));
        allowed.insert(model.usb);
    }
    for &usb in RECEIVERS {
        assert!(allowed.insert(usb));
    }
    use crate::mouse::models::{X1, X1_RECEIVER};
    allowed.extend([X1.usb, X1_RECEIVER]);
    let mut rules = BTreeSet::new();
    for rule in include_str!("../../70-atk-a9.rules").lines() {
        let field = |key| rule.split_once(key).unwrap().1.split('"').next().unwrap();
        let vid = field("ENV{ID_VENDOR_ID}==\"");
        for pid in field("ENV{ID_MODEL_ID}==\"").split('|') {
            let usb = u32::from_str_radix(&format!("{vid}{pid}"), 16).unwrap();
            assert!(rules.insert(usb));
            let id = format!("0003:0000{vid}:0000{pid}").to_uppercase();
            let (vendor, product) = usb_ids(&id).unwrap();
            let interface = field("ATTRS{bInterfaceNumber}==\"");
            if usb == X1.usb || usb == X1_RECEIVER {
                assert_eq!(interface, "02");
                assert_eq!(identify_usb(vendor, product), None);
            } else {
                assert_eq!(interface, "01");
                assert_eq!(
                    identify_usb(vendor, product),
                    Some((usb, RECEIVERS.contains(&usb)))
                );
            }
        }
    }
    assert_eq!(allowed, rules);
    for id in [
        "0005:0000373B:00001117",
        "0003:0000373B:0000FFFF",
        "0003:00003554:0000F400",
        "0003:00001234:00001117",
    ] {
        assert_eq!(usb_ids(id).and_then(|(v, p)| identify_usb(v, p)), None);
    }
}

#[test]
fn only_the_atk_usb_configuration_collection_matches() {
    assert_eq!(identify_usb(0x373b, 0x1117), Some((0x373b_1117, false)));
    assert_eq!(identify_usb(0x373b, 0x111b), Some((0x373b_111b, true)));
    assert!(windows_collection(true, 1, 0xff02, 2));
    assert!(!windows_collection(false, 1, 0xff02, 2));
    for interface in [-1, 0, 2] {
        assert!(!windows_collection(true, interface, 0xff02, 2));
    }
    for (page, usage) in [(1, 2), (1, 6), (0xff01, 2), (0xff02, 1)] {
        assert!(!windows_collection(true, 1, page, usage));
    }
}

#[test]
fn captured_atk_array_reports_accept_button_or_value_caps() {
    let mut descriptor = [
        0x06, 0x02, 0xff, 0x09, 0x02, 0xa1, 0x01, 0x85, 0x08, 0x15, 0x00, 0x26, 0xff, 0x00, 0x75,
        0x08, 0x95, 0x10, 0x09, 0x02, 0x81, 0x00, 0x09, 0x02, 0x91, 0x00, 0xc0,
    ];
    assert!(hidraw_descriptor(&descriptor));
    let bytes = u16::from(descriptor[17]) + 1;
    for (buttons, values) in [(1, 0), (0, 1), (1, 1)] {
        assert!(windows_report(bytes, buttons, values, |id| id == descriptor[8]));
    }

    descriptor[8] = 9;
    assert!(!hidraw_descriptor(&descriptor));
    assert!(!windows_report(bytes, 1, 0, |id| id == descriptor[8]));
    assert!(!windows_report(bytes, 0, 1, |id| id == descriptor[8]));
}

#[test]
fn rejects_empty_or_wrong_length_reports_including_the_id_byte() {
    assert!(!windows_report(17, 0, 0, |_| true));
    assert!(!windows_report(16, 1, 0, |_| true));
    assert!(!windows_report(18, 0, 1, |_| true));
}
