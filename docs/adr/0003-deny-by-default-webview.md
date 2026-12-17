# 3. The webview is denied everything by default

**Status:** accepted

The main window can call Rust, so anything that runs in it could act for the user.

- Commands are declared in `build.rs`, which makes Tauri deny each one until
  `capabilities/main.json` allows it.
- The content security policy allows only bundled files. The page cannot contact the network.
- The window cannot navigate away or open other windows.
- Incoming HTML mail is never placed in this webview. It is rendered in an isolated document
  without access to commands.

The cost is that a new command needs three registrations. [CONTRIBUTING.md](../../CONTRIBUTING.md)
lists them.
