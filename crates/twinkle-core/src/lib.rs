//! Core hardware layer for `twinkle-rs`.
//!
//! Phase 1 covers only display discovery (stable hardware identifiers) and
//! DDC/CI VCP reads/writes. WMI laptop-panel brightness, coalescing queues,
//! configuration persistence, and UI hosting belong to later phases.

pub mod ddc;
pub mod error;
pub mod monitor;
mod util;

pub use ddc::{PhysicalMonitor, VcpFeature, VCP_BRIGHTNESS};
pub use error::{CoreError, Result};
pub use monitor::{enumerate_monitors, Monitor, MonitorInfo};
