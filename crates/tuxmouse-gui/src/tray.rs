//! What the system-tray icon shows: the text inside the penguin's belly,
//! its colour class, the context menu's info line and the tooltip. Pure
//! logic; `cpp/tray.cpp` only paints and publishes what this computes.

use crate::state::{Link, State};
use tuxmouse_core::model::ConnectionMode;

/// At or below this battery level the number turns amber.
pub const LOW_PERCENT: u8 = 20;
/// At or below this battery level the number turns red.
pub const CRITICAL_PERCENT: u8 = 10;

/// Colour of the number (matches `TrayIcon::Level` in `cpp/tray.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Normal = 0,
    Low = 1,
    Critical = 2,
}

/// Outline opacity (matches `TrayIcon::Dim` in `cpp/tray.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dim {
    /// Full opacity: the mouse is connected.
    None = 0,
    /// 50 %: the receiver is present but the mouse is asleep / off.
    Asleep = 1,
    /// 40 %: no supported device.
    Disconnected = 2,
}

/// Everything the tray shows. Compared as a whole so the C++ side is only
/// called (and the icon only re-rendered) when something visible changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayView {
    /// Drawn inside the belly: "87%", "zZ", "–" or "" (no reading yet).
    pub icon_text: String,
    pub level: Level,
    pub charging: bool,
    pub dim: Dim,
    /// The disabled info line of the context menu.
    pub info: String,
    pub tooltip_title: String,
    pub tooltip_subtitle: String,
}

/// The inputs of [`TrayView`], separated from [`State`] for testing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrayInput {
    pub link: Link,
    pub model_name: Option<String>,
    pub battery: Option<u8>,
    pub charging: bool,
    pub connection: Option<ConnectionMode>,
    pub dpi: Option<u32>,
}

impl TrayInput {
    pub fn from_state(s: &State) -> Self {
        let dpi = s
            .device_stage()
            .and_then(|i| s.device.as_ref()?.dpi.stages.get(i).map(|st| st.x));
        TrayInput {
            link: s.link,
            model_name: s.model.map(|m| m.name.to_string()),
            battery: s.status.battery_percent,
            charging: s.status.charging == Some(true),
            connection: s.status.connection.or(s.connection),
            dpi,
        }
    }
}

/// "87%" — the text in the icon (no space: it has to fit).
pub fn battery_icon_text(percent: u8) -> String {
    format!("{}%", percent.min(100))
}

/// "87 %" — the text in menus and tooltips.
pub fn battery_text(percent: u8) -> String {
    format!("{} %", percent.min(100))
}

pub fn level_for(percent: u8) -> Level {
    if percent <= CRITICAL_PERCENT {
        Level::Critical
    } else if percent <= LOW_PERCENT {
        Level::Low
    } else {
        Level::Normal
    }
}

fn connection_text(c: ConnectionMode) -> &'static str {
    match c {
        ConnectionMode::Wireless => "2.4 GHz",
        ConnectionMode::Wired => "wired",
    }
}

pub fn view(i: &TrayInput) -> TrayView {
    let title = "TuxMouse".to_string();
    let name = i.model_name.clone().unwrap_or_else(|| "Mouse".into());
    match i.link {
        Link::NoDevice => TrayView {
            icon_text: "–".into(),
            level: Level::Normal,
            charging: false,
            dim: Dim::Disconnected,
            info: "Not connected".into(),
            tooltip_title: title,
            tooltip_subtitle: "No supported mouse connected".into(),
        },
        Link::Offline => {
            let mut sub = vec![name, "mouse asleep".to_string()];
            if let Some(c) = i.connection {
                sub.push(connection_text(c).into());
            }
            TrayView {
                icon_text: "zZ".into(),
                level: Level::Normal,
                charging: false,
                dim: Dim::Asleep,
                info: "Mouse asleep".into(),
                tooltip_title: title,
                tooltip_subtitle: sub.join(" · "),
            }
        }
        Link::Connected => {
            let mut info = Vec::new();
            let mut sub = vec![name];
            match i.battery {
                Some(p) => {
                    info.push(format!("Battery {}", battery_text(p)));
                    sub.push(battery_text(p));
                }
                None => info.push("Battery unknown".into()),
            }
            if i.charging {
                info.push("charging".into());
                sub.push("charging".into());
            }
            if let Some(c) = i.connection {
                sub.push(connection_text(c).into());
            }
            if let Some(d) = i.dpi {
                info.push(format!("DPI {d}"));
                sub.push(format!("DPI {d}"));
            }
            TrayView {
                icon_text: i.battery.map(battery_icon_text).unwrap_or_default(),
                level: i.battery.map(level_for).unwrap_or(Level::Normal),
                charging: i.charging,
                dim: Dim::None,
                info: info.join(" · "),
                tooltip_title: title,
                tooltip_subtitle: sub.join(" · "),
            }
        }
    }
}

/// The states drawn by `tuxmouse --render-tray-icons <dir>` (file stem and
/// view), so the PNGs come from exactly the code the tray uses.
pub fn sample_views() -> Vec<(String, TrayView)> {
    let base = TrayInput {
        link: Link::Connected,
        model_name: Some("Redragon M811 RGB Pro".into()),
        battery: None,
        charging: false,
        connection: Some(ConnectionMode::Wireless),
        dpi: Some(1000),
    };
    let mut out: Vec<(String, TrayView)> = [100u8, 87, 42, 15, 5]
        .into_iter()
        .map(|p| {
            (
                format!("b{p}"),
                view(&TrayInput {
                    battery: Some(p),
                    ..base.clone()
                }),
            )
        })
        .collect();
    out.push((
        "charging".into(),
        view(&TrayInput {
            battery: Some(64),
            charging: true,
            ..base.clone()
        }),
    ));
    out.push((
        "charging_low".into(),
        view(&TrayInput {
            battery: Some(8),
            charging: true,
            ..base.clone()
        }),
    ));
    out.push((
        "asleep".into(),
        view(&TrayInput {
            link: Link::Offline,
            ..base.clone()
        }),
    ));
    out.push((
        "disconnected".into(),
        view(&TrayInput {
            link: Link::NoDevice,
            model_name: None,
            connection: None,
            dpi: None,
            ..base
        }),
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn connected(battery: Option<u8>) -> TrayInput {
        TrayInput {
            link: Link::Connected,
            model_name: Some("Redragon M811 RGB Pro".into()),
            battery,
            charging: false,
            connection: Some(ConnectionMode::Wireless),
            dpi: Some(1000),
        }
    }

    #[test]
    fn battery_text_formatting() {
        assert_eq!(battery_icon_text(87), "87%");
        assert_eq!(battery_icon_text(100), "100%");
        assert_eq!(battery_icon_text(0), "0%");
        assert_eq!(battery_icon_text(250), "100%");
        assert_eq!(battery_text(32), "32 %");
    }

    #[test]
    fn thresholds() {
        assert_eq!(level_for(100), Level::Normal);
        assert_eq!(level_for(21), Level::Normal);
        assert_eq!(level_for(20), Level::Low);
        assert_eq!(level_for(11), Level::Low);
        assert_eq!(level_for(10), Level::Critical);
        assert_eq!(level_for(0), Level::Critical);
    }

    #[test]
    fn connected_view() {
        let v = view(&connected(Some(32)));
        assert_eq!(v.icon_text, "32%");
        assert_eq!(v.level, Level::Normal);
        assert_eq!(v.dim, Dim::None);
        assert!(!v.charging);
        assert_eq!(v.info, "Battery 32 % · DPI 1000");
        assert_eq!(v.tooltip_title, "TuxMouse");
        assert_eq!(
            v.tooltip_subtitle,
            "Redragon M811 RGB Pro · 32 % · 2.4 GHz · DPI 1000"
        );
    }

    #[test]
    fn charging_tooltip() {
        let v = view(&TrayInput {
            charging: true,
            ..connected(Some(32))
        });
        assert!(v.charging);
        assert_eq!(v.info, "Battery 32 % · charging · DPI 1000");
        assert_eq!(
            v.tooltip_subtitle,
            "Redragon M811 RGB Pro · 32 % · charging · 2.4 GHz · DPI 1000"
        );
        // Low batteries keep their warning colour while charging.
        let v = view(&TrayInput {
            charging: true,
            ..connected(Some(8))
        });
        assert_eq!(v.level, Level::Critical);
    }

    #[test]
    fn wired_and_unknown_battery() {
        let v = view(&TrayInput {
            connection: Some(ConnectionMode::Wired),
            dpi: None,
            ..connected(None)
        });
        assert_eq!(v.icon_text, "");
        assert_eq!(v.level, Level::Normal);
        assert_eq!(v.dim, Dim::None);
        assert_eq!(v.info, "Battery unknown");
        assert_eq!(v.tooltip_subtitle, "Redragon M811 RGB Pro · wired");
    }

    #[test]
    fn asleep_and_disconnected() {
        let v = view(&TrayInput {
            link: Link::Offline,
            ..connected(Some(50))
        });
        assert_eq!(v.icon_text, "zZ");
        assert_eq!(v.dim, Dim::Asleep);
        assert_eq!(v.info, "Mouse asleep");
        assert_eq!(
            v.tooltip_subtitle,
            "Redragon M811 RGB Pro · mouse asleep · 2.4 GHz"
        );

        let v = view(&TrayInput::default());
        assert_eq!(v.icon_text, "–");
        assert_eq!(v.dim, Dim::Disconnected);
        assert_eq!(v.info, "Not connected");
        assert_eq!(v.tooltip_subtitle, "No supported mouse connected");
    }

    #[test]
    fn samples_cover_every_state() {
        let s = sample_views();
        let names: Vec<_> = s.iter().map(|(n, _)| n.as_str()).collect();
        for n in [
            "b100",
            "b87",
            "b42",
            "b15",
            "b5",
            "charging",
            "asleep",
            "disconnected",
        ] {
            assert!(names.contains(&n), "{n}");
        }
        assert!(s.iter().any(|(_, v)| v.level == Level::Low));
        assert!(s.iter().any(|(_, v)| v.level == Level::Critical));
    }
}
