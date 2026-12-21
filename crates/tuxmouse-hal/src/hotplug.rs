//! udev hotplug monitor for hidraw nodes.

use crate::HalError;
use crate::discovery::{HidNodeInfo, SupportedId, matches_filter, node_from_device};
use nix::poll::{PollFd, PollFlags, PollTimeout};
use nix::sys::eventfd::{EfdFlags, EventFd};
use std::os::fd::{AsFd, BorrowedFd};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;

/// Hotplug notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugEvent {
    Added(HidNodeInfo),
    Removed(PathBuf),
}

/// Background thread blocking on the udev monitor socket (zero idle CPU).
/// Dropping the monitor stops and joins the thread.
pub struct HotplugMonitor {
    stop: Arc<EventFd>,
    handle: Option<JoinHandle<()>>,
}

impl HotplugMonitor {
    /// Start monitoring `hidraw` add/remove events for devices matching `filter`.
    ///
    /// The thread also exits when the receiving side of `sender` is closed
    /// (noticed on the next event).
    pub fn spawn(
        filter: Vec<SupportedId>,
        sender: async_channel::Sender<HotplugEvent>,
    ) -> Result<Self, HalError> {
        let stop = Arc::new(
            EventFd::from_flags(EfdFlags::EFD_CLOEXEC)
                .map_err(|e| HalError::from_errno(e, std::path::Path::new("eventfd")))?,
        );
        let stop_thread = Arc::clone(&stop);
        // udev handles are !Send, so the socket is created inside the thread and
        // setup errors are reported back through this channel.
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), HalError>>();
        let handle = std::thread::Builder::new()
            .name("tuxmouse-hotplug".into())
            .spawn(move || {
                let socket = match udev::MonitorBuilder::new()
                    .and_then(|b| b.match_subsystem("hidraw"))
                    .and_then(|b| b.listen())
                {
                    Ok(s) => {
                        let _ = ready_tx.send(Ok(()));
                        s
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(HalError::Io(e)));
                        return;
                    }
                };
                run(socket, &stop_thread, &filter, &sender);
            })
            .map_err(HalError::Io)?;
        match ready_rx.recv() {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                let _ = handle.join();
                return Err(e);
            }
            Err(_) => {
                return Err(HalError::Protocol(
                    "hotplug thread died during setup".into(),
                ));
            }
        }
        Ok(Self {
            stop,
            handle: Some(handle),
        })
    }

    /// Stop the thread and wait for it.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if let Some(h) = self.handle.take() {
            let _ = self.stop.write(1);
            let _ = h.join();
        }
    }
}

impl Drop for HotplugMonitor {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn run(
    socket: udev::MonitorSocket,
    stop: &EventFd,
    filter: &[SupportedId],
    sender: &async_channel::Sender<HotplugEvent>,
) {
    // Remove events carry no hid parent, so remember which nodes matched.
    let mut known: std::collections::HashSet<PathBuf> = crate::discovery::discover(filter)
        .map(|v| v.into_iter().map(|n| n.devnode).collect())
        .unwrap_or_default();
    loop {
        let sock_fd: BorrowedFd<'_> = socket.as_fd();
        let mut fds = [
            PollFd::new(sock_fd, PollFlags::POLLIN),
            PollFd::new(stop.as_fd(), PollFlags::POLLIN),
        ];
        match nix::poll::poll(&mut fds, PollTimeout::NONE) {
            Ok(_) => {}
            Err(nix::errno::Errno::EINTR) => continue,
            Err(e) => {
                log::error!("hotplug poll failed: {e}");
                return;
            }
        }
        if fds[1]
            .revents()
            .is_some_and(|r| r.contains(PollFlags::POLLIN))
        {
            return;
        }
        let sock_ready = fds[0].revents().is_some_and(|r| !r.is_empty());
        if !sock_ready {
            continue;
        }
        for event in socket.iter() {
            let ev = match event.event_type() {
                udev::EventType::Add => match node_from_device(&event) {
                    Some(n) if matches_filter(n.vid, n.pid, filter) => {
                        known.insert(n.devnode.clone());
                        HotplugEvent::Added(n)
                    }
                    _ => continue,
                },
                udev::EventType::Remove => match event.devnode() {
                    Some(p) if known.remove(p) => HotplugEvent::Removed(p.to_owned()),
                    _ => continue,
                },
                _ => continue,
            };
            if sender.send_blocking(ev).is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires udev"]
    fn spawn_and_stop() {
        let (tx, _rx) = async_channel::unbounded();
        let m = HotplugMonitor::spawn(
            vec![SupportedId {
                vid: 0x258a,
                pid: 0x2f,
            }],
            tx,
        )
        .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
        m.stop();
    }
}
