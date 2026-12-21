//! Portable profile file format (`*.json`).

use crate::model::DeviceConfig;
use serde::{Deserialize, Serialize};

/// Value of [`ProfileFile::format`].
pub const PROFILE_FORMAT: &str = "tuxmouse-profile";
/// Current [`ProfileFile::version`].
pub const PROFILE_VERSION: u32 = 1;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ProfileError {
    #[error("not valid JSON: {0}")]
    Json(String),
    #[error("not a TuxMouse profile file (format is {found:?}, expected \"tuxmouse-profile\")")]
    WrongFormat { found: String },
    #[error(
        "unsupported profile version {found} (this build understands version {PROFILE_VERSION})"
    )]
    UnsupportedVersion { found: u64 },
    #[error("profile is for model {found:?}, but the connected model is {expected:?}")]
    WrongModel { found: String, expected: String },
    #[error("profile content is invalid: {0}")]
    Invalid(String),
}

/// A saved configuration plus metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileFile {
    pub format: String,
    pub version: u32,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub model_id: String,
    /// `tuxmouse-core` version that wrote the file.
    pub created_with: String,
    pub config: DeviceConfig,
}

impl ProfileFile {
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        model_id: impl Into<String>,
        config: DeviceConfig,
    ) -> Self {
        ProfileFile {
            format: PROFILE_FORMAT.to_string(),
            version: PROFILE_VERSION,
            name: name.into(),
            description: description.into(),
            model_id: model_id.into(),
            created_with: crate::version::VERSION.to_string(),
            config,
        }
    }

    pub fn to_json_pretty(&self) -> String {
        // Plain data with string keys: serialisation cannot fail.
        serde_json::to_string_pretty(self).expect("profile serialisation is infallible")
    }

    /// Parses and checks `format` and `version`.
    pub fn from_json(s: &str) -> Result<Self, ProfileError> {
        let v: serde_json::Value =
            serde_json::from_str(s).map_err(|e| ProfileError::Json(e.to_string()))?;
        let obj = v.as_object().ok_or_else(|| ProfileError::WrongFormat {
            found: "<not an object>".into(),
        })?;
        match obj.get("format").and_then(|f| f.as_str()) {
            Some(PROFILE_FORMAT) => {}
            Some(other) => {
                return Err(ProfileError::WrongFormat {
                    found: other.to_string(),
                });
            }
            None => {
                return Err(ProfileError::WrongFormat {
                    found: "<missing>".into(),
                });
            }
        }
        match obj.get("version").and_then(|n| n.as_u64()) {
            Some(n) if n == u64::from(PROFILE_VERSION) => {}
            Some(n) => return Err(ProfileError::UnsupportedVersion { found: n }),
            None => {
                return Err(ProfileError::Invalid(
                    "missing or non-numeric \"version\"".into(),
                ));
            }
        }
        serde_json::from_value(v).map_err(|e| ProfileError::Invalid(e.to_string()))
    }

    /// [`from_json`](Self::from_json) plus a check that the profile targets `model_id`.
    pub fn from_json_for_model(s: &str, model_id: &str) -> Result<Self, ProfileError> {
        let p = Self::from_json(s)?;
        p.check_model(model_id)?;
        Ok(p)
    }

    pub fn check_model(&self, model_id: &str) -> Result<(), ProfileError> {
        if self.model_id == model_id {
            Ok(())
        } else {
            Err(ProfileError::WrongModel {
                found: self.model_id.clone(),
                expected: model_id.to_string(),
            })
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::model::*;
    use std::collections::BTreeMap;

    pub(crate) fn sample_config() -> DeviceConfig {
        let mut params = BTreeMap::new();
        params.insert(
            LightingEffect::Steady,
            EffectParams {
                speed: 2,
                brightness: 3,
                reverse: false,
                colors: vec![Rgb::new(255, 0, 16)],
            },
        );
        DeviceConfig {
            polling_rate: PollingRate::Hz125,
            dpi: DpiSettings {
                stages: vec![DpiStage {
                    x: 800,
                    y: 800,
                    color: Rgb::new(1, 2, 3),
                }],
                current: 0,
                xy_independent: false,
            },
            lighting: Lighting {
                effect: LightingEffect::Steady,
                params,
            },
            buttons: vec![
                ButtonAction::Mouse(MouseButton::Left),
                ButtonAction::Key {
                    modifiers: Modifiers(Modifiers::LCTRL),
                    keys: [4, 0],
                },
                ButtonAction::Macro {
                    slot: 0,
                    repeat: MacroRepeat::Times(2),
                },
            ],
            macros: vec![Macro {
                name: "m".into(),
                events: vec![
                    MacroEvent::KeyDown(4),
                    MacroEvent::Delay(10),
                    MacroEvent::KeyUp(4),
                ],
            }],
        }
    }

    const GOLDEN: &str = r##"{
  "format": "tuxmouse-profile",
  "version": 1,
  "name": "Test",
  "description": "d",
  "model_id": "m811",
  "created_with": "0.1.0",
  "config": {
    "polling_rate": "Hz125",
    "dpi": {
      "stages": [
        {
          "x": 800,
          "y": 800,
          "color": {
            "r": 1,
            "g": 2,
            "b": 3
          }
        }
      ],
      "current": 0,
      "xy_independent": false
    },
    "lighting": {
      "effect": "Steady",
      "params": {
        "Steady": {
          "speed": 2,
          "brightness": 3,
          "reverse": false,
          "colors": [
            {
              "r": 255,
              "g": 0,
              "b": 16
            }
          ]
        }
      }
    },
    "buttons": [
      {
        "Mouse": "Left"
      },
      {
        "Key": {
          "modifiers": 1,
          "keys": [
            4,
            0
          ]
        }
      },
      {
        "Macro": {
          "slot": 0,
          "repeat": {
            "Times": 2
          }
        }
      }
    ],
    "macros": [
      {
        "name": "m",
        "events": [
          {
            "KeyDown": 4
          },
          {
            "Delay": 10
          },
          {
            "KeyUp": 4
          }
        ]
      }
    ]
  }
}"##;

    fn sample() -> ProfileFile {
        let mut p = ProfileFile::new("Test", "d", "m811", sample_config());
        p.created_with = "0.1.0".into();
        p
    }

    #[test]
    fn golden_json() {
        assert_eq!(sample().to_json_pretty(), GOLDEN);
    }

    #[test]
    fn golden_parses_back() {
        assert_eq!(ProfileFile::from_json(GOLDEN).unwrap(), sample());
    }

    #[test]
    fn roundtrip() {
        let p = ProfileFile::new("x", "", "m811", sample_config());
        assert_eq!(p.created_with, crate::version::VERSION);
        assert_eq!(ProfileFile::from_json(&p.to_json_pretty()).unwrap(), p);
    }

    #[test]
    fn rejects_wrong_format() {
        let s = GOLDEN.replace("tuxmouse-profile", "something-else");
        let e = ProfileFile::from_json(&s).unwrap_err();
        assert!(matches!(e, ProfileError::WrongFormat { .. }));
        assert!(e.to_string().contains("something-else"));
        assert!(matches!(
            ProfileFile::from_json("[]"),
            Err(ProfileError::WrongFormat { .. })
        ));
        assert!(matches!(
            ProfileFile::from_json("{}"),
            Err(ProfileError::WrongFormat { .. })
        ));
    }

    #[test]
    fn rejects_wrong_version() {
        let s = GOLDEN.replace("\"version\": 1", "\"version\": 2");
        assert_eq!(
            ProfileFile::from_json(&s).unwrap_err(),
            ProfileError::UnsupportedVersion { found: 2 }
        );
        // A future version with a different body still reports the version first.
        let future = r#"{"format":"tuxmouse-profile","version":9,"stuff":true}"#;
        assert_eq!(
            ProfileFile::from_json(future).unwrap_err(),
            ProfileError::UnsupportedVersion { found: 9 }
        );
    }

    #[test]
    fn rejects_bad_json_and_body() {
        assert!(matches!(
            ProfileFile::from_json("not json"),
            Err(ProfileError::Json(_))
        ));
        let s = r#"{"format":"tuxmouse-profile","version":1}"#;
        assert!(matches!(
            ProfileFile::from_json(s),
            Err(ProfileError::Invalid(_))
        ));
    }

    #[test]
    fn model_check() {
        assert!(ProfileFile::from_json_for_model(GOLDEN, "m811").is_ok());
        let e = ProfileFile::from_json_for_model(GOLDEN, "other").unwrap_err();
        assert_eq!(
            e,
            ProfileError::WrongModel {
                found: "m811".into(),
                expected: "other".into()
            }
        );
        assert!(e.to_string().contains("other"));
    }
}
