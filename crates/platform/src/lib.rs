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
pub use toast::{Toast, clear_toasts, show_toast, toasts_allowed};

/// What a person did with a notification. Only Windows lets them reply in it.
#[derive(Debug, PartialEq, Eq)]
pub enum ToastResponse {
    Opened,
    Replied(String),
    Pressed(String),
}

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

/// Whether the system can show a window material behind the application: Mica, which Windows has
/// from Windows 11 (build 22000). Elsewhere the window stays opaque.
pub fn has_window_material() -> bool {
    #[cfg(windows)]
    {
        windows_build().is_some_and(|build| build >= 22_000)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// The build of Windows, from the version the system reports to apps, which is not adjusted for
/// compatibility like the older version calls.
#[cfg(windows)]
fn windows_build() -> Option<u64> {
    use windows::System::Profile::AnalyticsInfo;
    let version = AnalyticsInfo::VersionInfo().ok()?.DeviceFamilyVersion().ok()?;
    let packed: u64 = version.to_string().parse().ok()?;
    // Four 16-bit parts: major, minor, build, revision.
    Some((packed >> 16) & 0xFFFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_is_a_supported_desktop_platform() {
        assert!(["windows", "linux", "macos"].contains(&HostInfo::current().os));
    }

    #[cfg(windows)]
    #[test]
    fn reads_the_windows_build() {
        assert!(windows_build().is_some_and(|build| build >= 10_240), "{:?}", windows_build());
    }
}
