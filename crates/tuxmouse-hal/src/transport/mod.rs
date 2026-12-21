//! Device transports.

pub mod hidraw;
pub mod mock;

use crate::HalError;

/// Raw report transport to a HID device.
pub trait Transport: Send {
    /// Send a feature report; `data[0]` = report id.
    fn set_feature(&mut self, data: &[u8]) -> Result<(), HalError>;
    /// Read a feature report; `buf[0]` = report id. Returns bytes written (incl. id).
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError>;
    /// Read an input report, waiting up to `timeout_ms` (negative = forever).
    /// Returns `Err(HalError::Timeout)` on timeout.
    fn read_input(&mut self, buf: &mut [u8], timeout_ms: i32) -> Result<usize, HalError>;
    /// Human-readable description (for logs/UI).
    fn describe(&self) -> String;
}

pub(crate) fn hex(data: &[u8]) -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(data.len() * 2);
    for b in data {
        let _ = write!(s, "{b:02x}");
    }
    s
}
