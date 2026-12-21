//! TuxMouse core: device-independent data model, capabilities and profile files.
//!
//! This crate performs no I/O on devices and contains no `unsafe`.
#![forbid(unsafe_code)]

pub mod caps;
pub mod describe;
pub mod keys;
pub mod model;
pub mod profile;
pub mod store;
pub mod validate;

pub use describe::{describe, describe_macro_event};
pub use profile::{ProfileError, ProfileFile};
pub use store::{AppRule, AppSettings, ProfileEntry, ProfileLibrary, StoreError, Theme};
pub use validate::{ValidationIssue, validate};

pub mod version {
    /// Crate version string.
    pub const VERSION: &str = env!("CARGO_PKG_VERSION");
}
