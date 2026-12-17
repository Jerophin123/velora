//! # velora-platform
//!
//! **Responsibility:** operating-system integration behind a portable interface: host
//! identification, the credential store, and the notifications of Windows, which can be answered.
//! Tray, autostart and the notifications of other systems live in the desktop shell.

mod credentials;
#[cfg(windows)]
mod toast;

pub use credentials::SystemCredentialStore;
#[cfg(windows)]
pub use toast::{Toast, ToastResponse, clear_toasts, show_toast, toasts_allowed};

/// Operating system and CPU architecture the application was built for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostInfo {
    pub os: &'static str,
    pub arch: &'static str,
}

impl HostInfo {
    pub const fn current() -> Self {
        Self { os: std::env::consts::OS, arch: std::env::consts::ARCH }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_is_a_supported_desktop_platform() {
        assert!(["windows", "linux", "macos"].contains(&HostInfo::current().os));
    }
}
