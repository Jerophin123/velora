# Releasing

`scripts/package.sh` and the checks on main build installers for testing. A push to a `release/` branch
builds packages for every system and runs installation checks on Windows and Linux without publishing.
The Release workflow requires the updater signing key even on a branch. Updater signatures are separate
from Windows code signing and Apple signing and notarisation.

Pushing a `v*` tag publishes the packages and the notes in `docs/release/notes` after the checks pass.
Tags starting with `v0.` or containing a hyphen, such as `v1.1.0-beta.1`, publish as pre-releases.
Other version tags, including `v1.0.0`, publish as normal releases.

## Before the first public release

| Needed                             | Who         | Notes                                                             |
| ---------------------------------- | ----------- | ----------------------------------------------------------------- |
| A licence                          | Owner       | [Apache License, Version 2.0](../../LICENSE)                       |
| Complete legal documents           | Owner       | The [privacy notice](../legal/privacy.md), [terms](../legal/terms.md) and [notice about the assistant](../legal/ai.md) have marked gaps and need a lawyer |
| A security contact                 | Owner       | For [SECURITY.md](../../SECURITY.md)                              |
| The identifier `dev.velora.desktop` | Owner      | It names the data folder. Changing it later makes existing data appear lost |
| OAuth registrations                | Owner       | See [OAuth registration](../development/oauth.md)                 |
| A Windows signing certificate      | Owner       | `bundle.windows.signCommand` in `tauri.conf.json`                 |
| An Apple developer account         | Owner       | Signing and notarisation through `APPLE_*` variables              |
| Signing keys for updates and apt   | Owner       | Set `TAURI_SIGNING_PRIVATE_KEY` in repository secrets and `APT_SIGNING_KEY` in the `github-pages` environment |
| Green CI on three platforms        | Maintainer  | See the Actions page                                              |
| A pass with real accounts          | Maintainer  | [Live test](../testing/strategy.md#real-accounts)                 |

Keep every key in the CI's secret store, never in the repository.

## Steps

1. Set the version in `apps/desktop/package.json` and in the root `Cargo.toml`. They must match.
2. Run `node scripts/licences.mjs --check`, then `scripts/verify.sh`, `pnpm e2e:performance` and the live test.
3. Review the version notes and the in-app entry. With owner approval, push the candidate to a
   `release/` branch such as `release/1.0`. Wait for the checks and inspect every package.
4. On clean test machines, check signatures, installation, startup, sign-in, notifications and data
   retention on uninstall. Install over the previous version and check accounts, mail and drafts.
5. With owner approval, tag the tested commit and push the tag. Check the release status, notes,
   packages and `SHA256SUMS.txt`. Wait for the Apt repository workflow and check the live manifest
   version. Run the Update workflow and verify the published packages on clean machines before announcing.

## The package server for Ubuntu and Debian

The *Apt repository* workflow checks the DEB files against each release's checksums, signs the repository
metadata and publishes the repository on GitHub Pages. The Release workflow starts it after publication.
It reads the private key from the secret `APT_SIGNING_KEY` of the `github-pages` environment.
The public key is `packaging/apt/velora.asc`. Keep an offline backup of the private key. Losing it
means everyone has to add a new key by hand before they get updates again.

## Updates

Installed copies read `https://jerophin123.github.io/velora/updates.json` once a day, or when asked. They
install only a package that is signed with the key in `apps/desktop-shell/tauri.conf.json`, for exactly the
version that the list names.

The release workflow signs the packages with the secret `TAURI_SIGNING_PRIVATE_KEY`, and
`scripts/update-manifest.mjs` writes the list. The *Apt repository* workflow then puts it on GitHub Pages, so
nobody is offered a version before its packages are there.

DEB and RPM packages leave updates to the system.

Run the *Update* workflow after every release. It installs an older VELORA on Windows and macOS, which then
has to update itself to the published version.

A lost private key means that installed copies can never be updated again.

## Go back

Migrations only go forward, and an older version refuses a newer database. To go back, install the older
version and restore a backup that it made.
