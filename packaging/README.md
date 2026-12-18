# Install VELORA 1.0.0

Choose one installation method. Back up existing mail and drafts before changing an installation.
The Windows installers have no publisher signature. macOS may block the ad hoc signed app because
Apple has not notarised it. See the [release checks](../docs/release/readiness.md).

## Homebrew on macOS

On macOS 14 or later, add the project tap once. The cask selects the Apple silicon or Intel DMG.

```sh
brew tap jerophin123/velora https://github.com/Jerophin123/velora.git
brew install --cask jerophin123/velora/velora
```

## Windows

The [release](https://github.com/Jerophin123/velora/releases/tag/v1.0.0) includes a WinGet manifest
and a Chocolatey package. Both install the MSI for x64 or ARM64. Use the same MSI installation
method for subsequent upgrades. Run the commands for your chosen manager in an elevated PowerShell
window. Both examples download into a new folder.

### WinGet

The [community submission](https://github.com/microsoft/winget-pkgs/pull/510880) is pending.
Use the local manifest until the package is listed.

A local manifest requires WinGet's LocalManifestFiles setting. If the setting is off and your
computer permits local manifests, enable it with `winget settings --enable LocalManifestFiles`.
Restore the setting afterwards with `winget settings --disable LocalManifestFiles` if you enabled it
for this installation.

```powershell
$dir = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([guid]::NewGuid().ToString()))
Invoke-WebRequest 'https://github.com/Jerophin123/velora/releases/download/v1.0.0/velora-winget-1.0.0.zip' -OutFile "$dir\manifest.zip"
Expand-Archive "$dir\manifest.zip" "$dir\manifest"
winget install --manifest "$dir\manifest"
```

### Chocolatey

Use the package from the release as a local source. This command does not require a listing on the
Chocolatey Community Repository.

```powershell
$dir = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([guid]::NewGuid().ToString()))
Invoke-WebRequest 'https://github.com/Jerophin123/velora/releases/download/v1.0.0/velora.1.0.0.nupkg' -OutFile "$dir\velora.1.0.0.nupkg"
choco install velora --source "$dir" --version 1.0.0
```

## Arch Linux

The [AUR package files](aur/velora-bin) build `velora-bin` from the published DEB. There is no AUR
listing yet. The files support
x86_64 and aarch64. The commands use the release archive directly. Install `base-devel` first,
then run as a regular user. Review the PKGBUILD before building it.

```sh
mkdir velora-bin && cd velora-bin
curl -fLO https://github.com/Jerophin123/velora/releases/download/v1.0.0/velora-bin-1.0.0.tar.gz
tar -xzf velora-bin-1.0.0.tar.gz
cat PKGBUILD
makepkg -si
```

## Maintaining the packages

For each release update the versions, download URLs and hashes from the published SHA256SUMS.txt.
Read both MSI product codes from the new installers. Regenerate `.SRCINFO` with
`makepkg --printsrcinfo > .SRCINFO`. Run the Package managers workflow on the new commit.
Publish the ZIP, nupkg and Arch source archive from the successful jobs with their own checksum file.
The tap reads `Casks/velora.rb` directly from the default branch.
