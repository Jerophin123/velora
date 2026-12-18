# Building

## Prerequisites

- [Rust](https://rustup.rs) stable, 1.94 or newer
- Node.js 24
- pnpm 12, or `corepack enable`

**Windows:** Visual Studio Build Tools with the C++ workload:

```powershell
winget install Microsoft.VisualStudio.BuildTools --override "--passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

**macOS:** `xcode-select --install`

**Debian and Ubuntu:**

```sh
sudo apt install build-essential curl file libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev
```

## Build

```sh
pnpm install
pnpm dev                       # run with hot reload
pnpm tauri build --no-bundle   # target/release/velora
pnpm tauri build               # also installers, in target/release/bundle
```

The shell scripts run in Git Bash on Windows.

Run `pnpm --filter @velora/desktop build` once before calling `cargo` directly: the Tauri build reads
`apps/desktop/dist`.

## Change the icon

Edit `apps/desktop-shell/icons/icon.svg`, run `pnpm tauri icon` on it, and keep only the files named in
`tauri.conf.json`. Update `Logo.tsx` to match.

The pictures in the Windows installers are drawn from the same mark: run `node scripts/installer-art.mjs`
after changing it. It needs Microsoft Edge and writes `apps/desktop-shell/installer/*.bmp`.
