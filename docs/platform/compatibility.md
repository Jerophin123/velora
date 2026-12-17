# Platforms

| Platform | Minimum                        | State                                                                 |
| -------- | ------------------------------ | --------------------------------------------------------------------- |
| Windows  | Windows 10 with WebView2, x64  | Windows 11: built, packaged, tested. Windows 10: not tried            |
| Windows on ARM | Windows 11, ARM64        | Installed, started and removed by CI. **Not used yet**                |
| macOS    | 14, Apple silicon and Intel    | Built and started on Apple silicon by CI, Intel only built. **Not used yet** |
| Linux    | WebKitGTK 4.1 and glibc 2.35   | Installed and started by CI on Ubuntu 22.04 and 24.04, Debian 12 and 13, and Fedora. **Not used yet** |

macOS 14 is the minimum because menus and tooltips use the popover API, which needs Safari 17. The
installers add WebView2 on Windows if it is missing.

| Integration                     | Windows | macOS     | Linux                      |
| ------------------------------- | ------- | --------- | -------------------------- |
| Credential store                | Tested  | Keychain, tested by CI | Secret Service, tested by CI |
| Single instance, window position | Tested | Untested  | Untested                   |
| System theme, live              | Tested  | Untested  | Untested                   |
| Notifications                   | Built, not checked by a test | Untested | Untested  |
| Tray, start at sign-in          | Built, not checked by a test | Untested | Needs an AppIndicator host |
| Download mark on attachments    | Yes     | No        | Not applicable             |
