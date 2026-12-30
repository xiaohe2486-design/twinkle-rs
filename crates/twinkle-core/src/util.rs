/// Decode a fixed-size, NUL-terminated UTF-16 buffer from a Win32 structure.
pub(crate) fn from_wide(wide: &[u16]) -> String {
    let len = wide
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..len])
}

/// Encode a Rust string as NUL-terminated UTF-16 for Win32 `PCWSTR` arguments.
pub(crate) fn to_wide_null(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::{from_wide, to_wide_null};

    #[test]
    fn from_wide_stops_at_first_nul() {
        let raw = [0x0044, 0x0045, 0x004C, 0x0000, 0x0058];
        assert_eq!(from_wide(&raw), "DEL");
    }

    #[test]
    fn from_wide_handles_a_full_buffer() {
        let raw = [0x0041, 0x0042];
        assert_eq!(from_wide(&raw), "AB");
    }

    #[test]
    fn to_wide_null_appends_terminator() {
        assert_eq!(to_wide_null("AB"), vec![0x0041, 0x0042, 0x0000]);
    }
}
