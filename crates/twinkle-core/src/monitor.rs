use std::mem::size_of;

use windows::core::PCWSTR;
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, DISPLAY_DEVICEW, HDC, HMONITOR,
    MONITORINFO, MONITORINFOEXW,
};

use crate::ddc::{PhysicalMonitor, VcpFeature, VCP_BRIGHTNESS};
use crate::error::{CoreError, Result};
use crate::util::{from_wide, to_wide_null};

/// Mirrors `EDD_GET_DEVICE_INTERFACE_NAME` from `winuser.h` (`0x00000001`).
///
/// It is declared locally instead of imported from `windows::Win32::...`
/// because the generated constant lives in a different module than
/// `EnumDisplayDevicesW`; keeping it here avoids feature/module churn while
/// using the documented Win32 flag value.
const EDD_GET_DEVICE_INTERFACE_NAME: u32 = 0x0000_0001;

/// Mirrors `MONITORINFOF_PRIMARY` from `winuser.h` (`0x00000001`).
const MONITORINFOF_PRIMARY: u32 = 0x0000_0001;

/// Stable, user-visible description of an active display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorInfo {
    /// Opaque, reboot-stable identifier used for config keys and deduplication.
    ///
    /// This is the monitor device interface path (`DISPLAY_DEVICEW.DeviceID`
    /// queried with `EDD_GET_DEVICE_INTERFACE_NAME`). The same value should be
    /// used to correlate a monitor with WMI hardware IDs in later phases.
    pub id: String,
    /// Friendly monitor name (for example `"DELL U2720Q"`).
    pub name: String,
    /// GDI adapter/display name, for example `"\\\\.\\DISPLAY1"`.
    pub device_name: String,
    /// Raw device interface path; empty when Windows did not provide one.
    pub device_id: String,
    /// Whether Windows marks this display as the primary display.
    pub is_primary: bool,
}

/// An active display together with its DDC/CI physical-monitor handles.
///
/// A single `Monitor` can contain more than one `PHYSICAL_MONITOR` (for
/// example a display with multiple DDC/CI-capable sub-devices). Methods using
/// VCP operate on the first physical monitor; callers needing explicit control
/// can inspect [`Monitor::physical_monitors`].
#[derive(Debug)]
pub struct Monitor {
    info: MonitorInfo,
    physical_monitors: Vec<PhysicalMonitor>,
    ddc_error: Option<String>,
}

impl Monitor {
    /// Stable metadata for this display.
    pub fn info(&self) -> &MonitorInfo {
        &self.info
    }

    /// DDC/CI handles owned by this display. Dropping the `Monitor` releases
    /// all of them.
    pub fn physical_monitors(&self) -> &[PhysicalMonitor] {
        &self.physical_monitors
    }

    /// Why DDC/CI handle acquisition failed, if it did.
    ///
    /// Handle-acquisition failures do not fail enumeration; the display is
    /// still returned with its metadata and no physical monitors.
    pub fn ddc_error(&self) -> Option<&str> {
        self.ddc_error.as_deref()
    }

    /// Read a VCP feature from the first physical monitor of this display.
    pub fn get_vcp_feature(&self, code: u8) -> Result<VcpFeature> {
        self.first_physical()?.get_vcp_feature(code)
    }

    /// Write a VCP feature on the first physical monitor of this display.
    pub fn set_vcp_feature(&self, code: u8, value: u32) -> Result<()> {
        self.first_physical()?.set_vcp_feature(code, value)
    }

    /// Read brightness (VCP `0x10`).
    pub fn brightness(&self) -> Result<VcpFeature> {
        self.get_vcp_feature(VCP_BRIGHTNESS)
    }

    /// Write brightness (VCP `0x10`).
    pub fn set_brightness(&self, value: u32) -> Result<()> {
        self.set_vcp_feature(VCP_BRIGHTNESS, value)
    }

    fn first_physical(&self) -> Result<&PhysicalMonitor> {
        self.physical_monitors
            .first()
            .ok_or_else(|| CoreError::NoDdcHandle {
                monitor_id: self.info.id.clone(),
            })
    }
}

/// Enumerate every active display and acquire its DDC/CI physical monitors.
///
/// Enumeration is synchronous by nature (Win32 GDI enumeration). A failure of
/// `EnumDisplayMonitors` or `GetMonitorInfoW` is returned as an error; DDC/CI
/// handle-acquisition failures are recorded per display in
/// [`Monitor::ddc_error`] so that non-DDC panels remain visible in the list.
pub fn enumerate_monitors() -> Result<Vec<Monitor>> {
    let mut hmonitors: Vec<HMONITOR> = Vec::new();

    // SAFETY: `EnumDisplayMonitors` is called synchronously. `hmonitors` is
    // passed by pointer through `LPARAM` and remains alive and exclusively
    // borrowed for the duration of the call; the callback only pushes into it.
    // `None::<&HDC>` means "the entire virtual screen"; `None` for the clip
    // rectangle is the documented option.
    let ok = unsafe {
        EnumDisplayMonitors(
            None::<&HDC>,
            None,
            Some(collect_hmonitor),
            LPARAM((&mut hmonitors as *mut Vec<HMONITOR>) as isize),
        )
    };
    if !ok.as_bool() {
        return Err(CoreError::last_win32("EnumDisplayMonitors"));
    }

    let mut monitors = Vec::with_capacity(hmonitors.len());
    for hmonitor in hmonitors {
        monitors.push(build_monitor(hmonitor)?);
    }
    Ok(monitors)
}

/// Callback invoked synchronously by `EnumDisplayMonitors` for each display.
unsafe extern "system" fn collect_hmonitor(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    // SAFETY: `lparam.0` is the pointer passed by `enumerate_monitors` to a
    // live `Vec<HMONITOR>`. The callback is invoked synchronously before that
    // call returns, so the pointer is valid and uniquely owned here.
    let hmonitors = &mut *(lparam.0 as *mut Vec<HMONITOR>);
    hmonitors.push(hmonitor);
    BOOL(1)
}

fn build_monitor(hmonitor: HMONITOR) -> Result<Monitor> {
    let mut monitor_info = MONITORINFOEXW {
        monitorInfo: MONITORINFO {
            cbSize: size_of::<MONITORINFOEXW>() as u32,
            ..Default::default()
        },
        ..Default::default()
    };

    // SAFETY: `monitor_info.monitorInfo.cbSize` is set to the size of the
    // `MONITORINFOEXW` structure that contains it, as required by
    // `GetMonitorInfoW`; the pointer is valid for writes and the handle comes
    // from `EnumDisplayMonitors`.
    let ok = unsafe { GetMonitorInfoW(hmonitor, &mut monitor_info.monitorInfo) };
    if !ok.as_bool() {
        return Err(CoreError::last_win32("GetMonitorInfoW"));
    }

    let device_name = from_wide(&monitor_info.szDevice);
    let (device_id, friendly_name) = query_display_device(&device_name);

    // The interface path is unique per monitor connector and survives reboots.
    // Fall back to the GDI device name only when Windows gives us no path.
    let id = if device_id.is_empty() {
        format!("gdi:{device_name}")
    } else {
        device_id.clone()
    };
    let name = if friendly_name.is_empty() {
        device_name.clone()
    } else {
        friendly_name
    };
    let info = MonitorInfo {
        id,
        name,
        device_name,
        device_id,
        is_primary: (monitor_info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0,
    };

    let (physical_monitors, ddc_error) = match acquire_physical_monitors(hmonitor) {
        Ok(monitors) => (monitors, None),
        Err(message) => (Vec::new(), Some(message)),
    };

    Ok(Monitor {
        info,
        physical_monitors,
        ddc_error,
    })
}

/// Ask the display adapter for the monitor's friendly name and device
/// interface path (`\\?\DISPLAY#...`).
fn query_display_device(device_name: &str) -> (String, String) {
    let wide_name = to_wide_null(device_name);
    let mut display = DISPLAY_DEVICEW {
        cb: size_of::<DISPLAY_DEVICEW>() as u32,
        ..Default::default()
    };

    // SAFETY: `wide_name` is NUL-terminated and outlives this call; `display`
    // is a valid writable DISPLAY_DEVICEW with `cb` initialized. `idevnum = 0`
    // asks for the monitor attached to this GDI display device.
    let ok = unsafe {
        EnumDisplayDevicesW(
            PCWSTR(wide_name.as_ptr()),
            0,
            &mut display,
            EDD_GET_DEVICE_INTERFACE_NAME,
        )
    };
    if !ok.as_bool() {
        return (String::new(), String::new());
    }

    (
        from_wide(&display.DeviceID),
        from_wide(&display.DeviceString),
    )
}

/// Acquire all physical monitors for `hmonitor`.
///
/// On error, every handle that was already returned by
/// `GetPhysicalMonitorsFromHMONITOR` is destroyed before returning.
fn acquire_physical_monitors(
    hmonitor: HMONITOR,
) -> std::result::Result<Vec<PhysicalMonitor>, String> {
    let mut count = 0u32;

    // SAFETY: `hmonitor` is a live display handle from EnumDisplayMonitors and
    // `count` is a valid writable `u32`.
    unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(hmonitor, &mut count) }
        .map_err(|error| format!("GetNumberOfPhysicalMonitorsFromHMONITOR failed: {error}"))?;

    if count == 0 {
        return Ok(Vec::new());
    }

    // Windows targets have a pointer width of at least 32 bits, so a `u32`
    // physical-monitor count always fits in `usize` there.
    let count = count as usize;
    let mut raw = vec![PHYSICAL_MONITOR::default(); count];

    // SAFETY: `raw` has exactly `count` entries as required by the API, and
    // `hmonitor` is live. On success every entry is owned by the returned
    // wrappers; on failure we destroy any non-null handles below.
    if let Err(error) = unsafe { GetPhysicalMonitorsFromHMONITOR(hmonitor, &mut raw) } {
        destroy_non_null_handles(&raw);
        return Err(format!("GetPhysicalMonitorsFromHMONITOR failed: {error}"));
    }

    Ok(raw.into_iter().map(PhysicalMonitor::from_raw).collect())
}

/// Best-effort cleanup for a partially filled `PHYSICAL_MONITOR` array.
///
/// `PHYSICAL_MONITOR::default()` has a null handle. The API's failure contract
/// does not promise that untouched entries are null, so only entries with a
/// non-null handle are passed to `DestroyPhysicalMonitors`.
fn destroy_non_null_handles(raw: &[PHYSICAL_MONITOR]) {
    let mut handles = Vec::with_capacity(raw.len());
    for monitor in raw {
        let handle = monitor.hPhysicalMonitor;
        // In windows 0.58, Win32 handle types such as HANDLE/HDC/HMONITOR are
        // raw pointers (`*mut c_void`), so null is the invalid sentinel for
        // physical-monitor handles.
        if !handle.is_null() {
            handles.push(*monitor);
        }
    }
    if !handles.is_empty() {
        // SAFETY: `handles` contains only descriptors with non-null handles
        // produced by `GetPhysicalMonitorsFromHMONITOR` during this acquisition
        // attempt, and each is destroyed once.
        let _ = unsafe { DestroyPhysicalMonitors(&handles) };
    }
}
