use std::fmt;

use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetVCPFeatureAndVCPFeatureReply, SetVCPFeature, PHYSICAL_MONITOR,
};

use crate::error::{CoreError, Result};
use crate::util::from_wide;

/// VCP code for luminance / brightness.
pub const VCP_BRIGHTNESS: u8 = 0x10;

/// Result of a VCP feature read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VcpFeature {
    /// VCP code that was queried (for example [`VCP_BRIGHTNESS`]).
    pub code: u8,
    /// Current value reported by the monitor.
    pub current: u32,
    /// Maximum value reported by the monitor.
    pub maximum: u32,
}

/// RAII owner of one `PHYSICAL_MONITOR` entry returned by Dxva2/DDC/CI.
///
/// Dropping this value calls `DestroyPhysicalMonitors` exactly once for the
/// underlying handle. The wrapper is deliberately neither `Clone` nor `Copy`
/// and does not implement `Send`/`Sync`, because the Win32 handle is
/// thread-affine and must be released on the thread that owns it.
pub struct PhysicalMonitor {
    raw: PHYSICAL_MONITOR,
}

impl PhysicalMonitor {
    pub(crate) fn from_raw(raw: PHYSICAL_MONITOR) -> Self {
        Self { raw }
    }

    /// Human-readable description reported by the monitor driver.
    pub fn description(&self) -> String {
        // `PHYSICAL_MONITOR` is `#[repr(C, packed(1))]`; copy the array out by
        // value before taking a reference so no unaligned reference is created.
        let description = self.raw.szPhysicalMonitorDescription;
        from_wide(&description)
    }

    /// Read a VCP feature (current value and maximum value).
    pub fn get_vcp_feature(&self, code: u8) -> Result<VcpFeature> {
        let handle = self.raw.hPhysicalMonitor;
        let mut current = 0u32;
        let mut maximum = 0u32;

        // SAFETY: `handle` is owned by `self` and remains valid until `Drop`.
        // `current` and `maximum` are valid writable `u32` locals; the optional
        // VCP code-type out-pointer is intentionally skipped (`None`).
        let ok = unsafe {
            GetVCPFeatureAndVCPFeatureReply(handle, code, None, &mut current, Some(&mut maximum))
        };
        if ok == 0 {
            return Err(CoreError::last_win32("GetVCPFeatureAndVCPFeatureReply"));
        }

        Ok(VcpFeature {
            code,
            current,
            maximum,
        })
    }

    /// Write a VCP feature value.
    pub fn set_vcp_feature(&self, code: u8, value: u32) -> Result<()> {
        let handle = self.raw.hPhysicalMonitor;

        // SAFETY: `handle` is owned by `self` and remains valid until `Drop`.
        let ok = unsafe { SetVCPFeature(handle, code, value) };
        if ok == 0 {
            return Err(CoreError::last_win32("SetVCPFeature"));
        }
        Ok(())
    }
}

impl Drop for PhysicalMonitor {
    fn drop(&mut self) {
        // SAFETY: `self.raw` is exactly the descriptor returned by
        // `GetPhysicalMonitorsFromHMONITOR`; its handle is destroyed exactly
        // once here. Taking a shared slice of the whole (possibly packed)
        // struct is fine; no field reference is formed. Errors are ignored
        // because `Drop` cannot report failures and the handle is gone either
        // way.
        let _ = unsafe { DestroyPhysicalMonitors(std::slice::from_ref(&self.raw)) };
    }
}

impl fmt::Debug for PhysicalMonitor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PhysicalMonitor")
            .field("description", &self.description())
            .finish_non_exhaustive()
    }
}
