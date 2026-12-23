//! In-memory transport for tests and the device simulator.

use super::{Transport, hex};
use crate::HalError;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

/// Direction of a recorded frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Host to device (set-feature).
    Out,
    /// Device to host (get-feature reply or input report).
    In,
}

/// Device side of a simulated transport.
pub trait DeviceSim {
    /// Host sent a feature report (`data[0]` = report id).
    fn on_set_feature(&mut self, data: &[u8]) -> Result<(), HalError>;
    /// Host requests a feature report; `buf[0]` = report id. Returns bytes written.
    fn on_get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError>;
    /// Pending input report, if any. Returns bytes written.
    fn next_input(&mut self, buf: &mut [u8]) -> Option<usize>;
}

/// Shared traffic log.
pub type TrafficLog = Arc<Mutex<Vec<(Direction, Vec<u8>)>>>;

/// Transport that delegates to a [`DeviceSim`] and (by default) records all traffic.
pub struct MockTransport {
    sim: Box<dyn DeviceSim + Send>,
    log: TrafficLog,
    recording: bool,
}

impl MockTransport {
    pub fn new(sim: Box<dyn DeviceSim + Send>) -> Self {
        Self {
            sim,
            log: Arc::default(),
            recording: true,
        }
    }

    /// Like [`Self::new`] but keeps no traffic log, which would grow without bound in a
    /// long-running simulator.
    pub(crate) fn unrecorded(sim: Box<dyn DeviceSim + Send>) -> Self {
        Self {
            recording: false,
            ..Self::new(sim)
        }
    }

    /// Snapshot of all traffic so far.
    pub fn traffic(&self) -> Vec<(Direction, Vec<u8>)> {
        self.log.lock().unwrap().clone()
    }

    /// Handle to the live log, usable after the transport has been boxed/moved.
    pub fn traffic_handle(&self) -> TrafficLog {
        Arc::clone(&self.log)
    }

    fn record(&self, dir: Direction, data: &[u8]) {
        if self.recording {
            self.log.lock().unwrap().push((dir, data.to_vec()));
        }
    }
}

impl Transport for MockTransport {
    fn set_feature(&mut self, data: &[u8]) -> Result<(), HalError> {
        self.record(Direction::Out, data);
        self.sim.on_set_feature(data)
    }

    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError> {
        let n = self.sim.on_get_feature(buf)?;
        self.record(Direction::In, &buf[..n.min(buf.len())]);
        Ok(n)
    }

    fn read_input(&mut self, buf: &mut [u8], _timeout_ms: i32) -> Result<usize, HalError> {
        match self.sim.next_input(buf) {
            Some(n) => {
                self.record(Direction::In, &buf[..n.min(buf.len())]);
                Ok(n)
            }
            None => Err(HalError::Timeout),
        }
    }

    fn describe(&self) -> String {
        "mock".into()
    }
}

/// Scripted simulator: expects a fixed sequence of set-feature frames and
/// serves canned get-feature / input replies in order.
#[derive(Debug, Default)]
pub struct ScriptedSim {
    expected_sets: VecDeque<Vec<u8>>,
    get_replies: VecDeque<Vec<u8>>,
    inputs: VecDeque<Vec<u8>>,
}

impl ScriptedSim {
    pub fn new() -> Self {
        Self::default()
    }

    /// Expect this exact set-feature frame next.
    pub fn expect_set(mut self, frame: &[u8]) -> Self {
        self.expected_sets.push_back(frame.to_vec());
        self
    }

    /// Queue a get-feature reply (frame includes the report id).
    pub fn reply_get(mut self, frame: &[u8]) -> Self {
        self.get_replies.push_back(frame.to_vec());
        self
    }

    /// Queue an input report.
    pub fn queue_input(mut self, frame: &[u8]) -> Self {
        self.inputs.push_back(frame.to_vec());
        self
    }

    /// True when every scripted frame has been consumed.
    pub fn is_finished(&self) -> bool {
        self.expected_sets.is_empty() && self.get_replies.is_empty() && self.inputs.is_empty()
    }
}

fn copy_into(src: &[u8], buf: &mut [u8]) -> usize {
    let n = src.len().min(buf.len());
    buf[..n].copy_from_slice(&src[..n]);
    n
}

impl DeviceSim for ScriptedSim {
    fn on_set_feature(&mut self, data: &[u8]) -> Result<(), HalError> {
        match self.expected_sets.pop_front() {
            Some(exp) if exp == data => Ok(()),
            Some(exp) => Err(HalError::Protocol(format!(
                "unexpected set-feature: got {}, expected {}",
                hex(data),
                hex(&exp)
            ))),
            None => Err(HalError::Protocol(format!(
                "unexpected set-feature: {}",
                hex(data)
            ))),
        }
    }

    fn on_get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError> {
        let reply = self
            .get_replies
            .pop_front()
            .ok_or_else(|| HalError::Protocol("no scripted get-feature reply".into()))?;
        Ok(copy_into(&reply, buf))
    }

    fn next_input(&mut self, buf: &mut [u8]) -> Option<usize> {
        self.inputs.pop_front().map(|f| copy_into(&f, buf))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripted_roundtrip_and_log() {
        let sim = ScriptedSim::new()
            .expect_set(&[5, 1, 2])
            .reply_get(&[5, 9, 9])
            .queue_input(&[7, 1]);
        let mut t = MockTransport::new(Box::new(sim));
        t.set_feature(&[5, 1, 2]).unwrap();
        let mut b = [5u8, 0, 0];
        assert_eq!(t.get_feature(&mut b).unwrap(), 3);
        assert_eq!(b, [5, 9, 9]);
        let mut i = [0u8; 8];
        assert_eq!(t.read_input(&mut i, 10).unwrap(), 2);
        assert!(matches!(t.read_input(&mut i, 10), Err(HalError::Timeout)));
        let log = t.traffic();
        assert_eq!(log.len(), 3);
        assert_eq!(log[0], (Direction::Out, vec![5, 1, 2]));
        assert_eq!(log[1].0, Direction::In);
    }

    #[test]
    fn scripted_mismatch_is_protocol_error() {
        let mut t = MockTransport::new(Box::new(ScriptedSim::new().expect_set(&[1])));
        assert!(matches!(t.set_feature(&[2]), Err(HalError::Protocol(_))));
        assert!(matches!(t.set_feature(&[1]), Err(HalError::Protocol(_)))); // script exhausted
    }
}
