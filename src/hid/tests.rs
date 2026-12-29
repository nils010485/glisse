use std::collections::VecDeque;

use super::*;

#[derive(Default)]
struct Sim {
    sent: Vec<Frame>,
    replies: VecDeque<Vec<u8>>,
    waits: Vec<Duration>,
    short_write: bool,
}

impl Reports for Sim {
    fn send(&mut self, request: &Frame) -> io::Result<usize> {
        self.sent.push(*request);
        Ok(request.len() - usize::from(self.short_write))
    }

    fn receive(&mut self, buf: &mut Buffer, timeout: Duration) -> Result<Option<usize>> {
        self.waits.push(timeout);
        let Some(report) = self.replies.pop_front() else {
            return Ok(None);
        };
        buf[..report.len()].copy_from_slice(&report);
        Ok(Some(report.len()))
    }
}

fn frame(command: u8, status: u8, address: u16) -> Frame {
    let mut packet = [0; 17];
    let [hi, lo] = address.to_be_bytes();
    packet[..5].copy_from_slice(&[8, command, status, hi, lo]);
    packet[16] = checksum(&packet[..16]);
    packet
}

#[test]
fn filters_unrelated_reports_without_resending_or_resetting_the_deadline() {
    let request = frame(READ, 0, 0x1234);
    let mut wrong_id = request;
    wrong_id[0] = 9;
    let mut oversized = request.to_vec();
    oversized.push(0);
    let mut port = Port(Sim::default());
    port.0.replies.extend([
        request[..16].to_vec(),
        oversized,
        wrong_id.to_vec(),
        frame(WRITE, 1, 0x1234).to_vec(),
        frame(READ, 1, 0x1235).to_vec(),
        frame(READ, 1, 0x1334).to_vec(),
        request.to_vec(),
    ]);
    assert_eq!(port.exchange(request).unwrap(), Some(request));
    assert_eq!(port.0.sent, [request]);
    assert_eq!(port.0.waits.len(), 7);
    assert!(port.0.waits[0] <= Duration::from_millis(600));
    assert!(port.0.waits.windows(2).all(|w| w[0] >= w[1]));
}

#[test]
fn only_write_acknowledgements_are_optional() {
    let mut port = Port(Sim::default());
    let write = frame(WRITE, 0, 0x1234);
    assert_eq!(port.exchange(write).unwrap(), None);
    assert!(port.0.waits[0] <= Duration::from_millis(50));
    for command in [READ, 0x05, 0x0f] {
        assert!(port.exchange(frame(command, 0, 0)).is_err());
    }
    let ack = frame(WRITE, 0, 0);
    port.0.replies.push_back(ack.to_vec());
    assert_eq!(port.exchange(write).unwrap(), Some(ack));
}

#[test]
fn writes_fail_on_short_send_disconnect_corruption_or_rejection() {
    let request = frame(WRITE, 0, 0);
    let mut port = Port(Sim::default());
    port.0.short_write = true;
    assert!(port.exchange(request).is_err());
    assert!(port.0.waits.is_empty());
    port.0.short_write = false;
    let mut corrupt = request;
    corrupt[16] ^= 1;
    for report in [vec![], corrupt.to_vec(), frame(WRITE, 1, 0).to_vec()] {
        port.0.replies.push_back(report);
        assert!(port.exchange(request).is_err());
    }
}

#[test]
fn opening_requires_the_same_connection() {
    let device = Device::mock();
    assert!(device.verify(Some(&device)).is_ok());
    assert!(device.verify(None).is_err());
    let mut other = device.clone();
    other.path.push("other");
    assert!(device.verify(Some(&other)).is_err());
    let mut other = device.clone();
    other.usb ^= 1;
    assert!(device.verify(Some(&other)).is_err());
    let mut other = device.clone();
    other.wireless = !device.wireless;
    assert!(device.verify(Some(&other)).is_err());
}
