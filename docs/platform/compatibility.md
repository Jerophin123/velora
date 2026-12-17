# Platforms

| Platform | Minimum                        | State                                                                 |
| -------- | ------------------------------ | --------------------------------------------------------------------- |
| Windows  | Windows 10 with WebView2, x64  | Windows 11: built, packaged, tested. Windows 10: not tried            |
| macOS    | 14, Apple silicon and Intel    | **Never built or run.** CI is configured but has not run              |
| Linux    | WebKitGTK 4.1 and glibc 2.35   | **Never built or run.** CI is configured but has not run              |

macOS 14 is the minimum because menus and tooltips use the popover API, which needs Safari 17. The
installers add WebView2 on Windows if it is missing.

| Integration                     | Windows | macOS     | Linux                      |
| ------------------------------- | ------- | --------- | -------------------------- |
| Credential store                | Tested  | Keychain, untested | Secret Service, untested |
| Single instance, window position | Tested | Untested  | Untested                   |
| System theme, live              | Tested  | Untested  | Untested                   |
| Notifications                   | Built, not checked by a test | Untested | Untested  |
| Tray, start at sign-in          | Built, not checked by a test | Untested | Needs an AppIndicator host |
| Download mark on attachments    | Yes     | No        | Not applicable             |
