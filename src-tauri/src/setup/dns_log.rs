//! One-time, consented change to the DNS Client log (ADR-0003, Q11): turn it on and, if the user
//! ticked the box, raise its size to 32 MB. Runs a FIXED wevtutil command through the UAC prompt;
//! nothing the UI sends reaches the command line except that one flag.

use super::elevate::{self, ElevateError};

pub const LARGE_LOG_BYTES: u64 = 32 * 1024 * 1024;

/// The exact wevtutil arguments. The UI shows the same command as the manual alternative.
pub fn arguments(increase_size: bool) -> String {
    let mut a = String::from("sl Microsoft-Windows-DNS-Client/Operational /e:true");
    if increase_size {
        a.push_str(&format!(" /ms:{LARGE_LOG_BYTES}"));
    }
    a
}

/// Blocks until the elevated command finishes (or the user declines). Call off the UI thread.
pub fn enable(increase_size: bool) -> Result<(), ElevateError> {
    elevate::run("wevtutil.exe", &arguments(increase_size))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_fixed() {
        assert_eq!(
            arguments(false),
            "sl Microsoft-Windows-DNS-Client/Operational /e:true"
        );
        assert_eq!(
            arguments(true),
            "sl Microsoft-Windows-DNS-Client/Operational /e:true /ms:33554432"
        );
    }
}
