use thiserror::Error;
use windows::Win32::Foundation::GetLastError;

/// Errors returned by the `twinkle-core` hardware layer.
#[derive(Debug, Error)]
pub enum CoreError {
    /// An error produced by a `windows` / `windows-core` helper.
    #[error("Windows API error: {0}")]
    Windows(#[from] windows::core::Error),

    /// A raw Win32 call returned `FALSE`/`0`, so `GetLastError` was captured
    /// immediately after the call returned.
    #[error("Win32 API `{function}` failed with error code {code}")]
    Win32 { function: &'static str, code: u32 },

    /// The monitor was enumerated, but DDC/CI handles could not be acquired.
    #[error("monitor '{monitor_id}' has no DDC/CI physical monitor handle")]
    NoDdcHandle { monitor_id: String },
}

impl CoreError {
    /// Capture the thread-local last-error code for a failed raw Win32 call.
    ///
    /// Callers must invoke this immediately after the failing call, before any
    /// other Win32 function can overwrite the thread-local error value.
    pub(crate) fn last_win32(function: &'static str) -> Self {
        // SAFETY: GetLastError has no preconditions, reads only thread-local
        // state, and cannot violate memory safety.
        let code = unsafe { GetLastError() }.0;
        Self::Win32 { function, code }
    }
}

/// Convenience result alias used across the crate.
pub type Result<T> = std::result::Result<T, CoreError>;
