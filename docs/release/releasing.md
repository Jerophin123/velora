# Releasing

`scripts/package.sh` and CI produce **unsigned** installers for testing. Pushing to a `release/` branch builds
them for every system and tries those for Linux; a tag such as `v0.1.0` also publishes them as a pre-release,
with the notes in `docs/release/notes`.

## Before the first public release

| Needed                             | Who         | Notes                                                             |
| ---------------------------------- | ----------- | ----------------------------------------------------------------- |
| A licence                          | Owner       | `LICENSE` reserves all rights until one is chosen                 |
| Complete legal documents           | Owner       | The [privacy notice](../legal/privacy.md), [terms](../legal/terms.md) and [notice about the assistant](../legal/ai.md) have marked gaps and need a lawyer |
| A security contact                 | Owner       | For [SECURITY.md](../../SECURITY.md)                              |
| The identifier `dev.velora.desktop` | Owner      | It names the data folder. Changing it later makes existing data appear lost |
| OAuth registrations                | Owner       | See [OAuth registration](../development/oauth.md)                 |
| A Windows signing certificate      | Owner       | `bundle.windows.signCommand` in `tauri.conf.json`                 |
| An Apple developer account         | Owner       | Signing and notarisation through `APPLE_*` variables              |
| An update key and address          | Owner       | Below                                                             |
| Green CI on three platforms        | Maintainer  | See the Actions page                                              |
| A pass with real accounts          | Maintainer  | [Live test](../testing/strategy.md#real-accounts)                 |

Keep every key in the CI's secret store, never in the repository.

## Steps

1. Set the version in `apps/desktop/package.json` and in the root `Cargo.toml`. They must match.
2. Run `node scripts/licences.mjs`, then `scripts/verify.sh`, `pnpm e2e:performance` and the live test.
3. Install over the previous version and check that accounts, mail and drafts are still there.
4. Build with the registrations and the update key set, then sign.
5. Check the signature of every package on a clean computer before publishing.

## The package server for Ubuntu and Debian

The *Apt repository* workflow signs the DEB packages of all releases and publishes them on GitHub Pages. A
release starts it. It reads the private key from the secret `APT_SIGNING_KEY` of the `github-pages`
environment; the public key is `packaging/apt/velora.asc`. Keep a copy of the private key offline: if it is
lost, everyone has to add a new key by hand before they get updates again.

## Updates

```sh
pnpm tauri signer generate -w velora-update.key     # keep the private key offline
VELORA_UPDATER_PUBKEY=… VELORA_UPDATER_ENDPOINT=https://… pnpm tauri build --config '{"bundle":{"createUpdaterArtifacts":true}}'
```

`TAURI_SIGNING_PRIVATE_KEY` signs the packages while building. The address must serve the
[manifest](https://v2.tauri.app/plugin/updater/#static-json-file) over HTTPS. VELORA looks for updates
only when asked, shows the version, and installs only packages that match the key. Without both values,
the About page says that the build does not update itself.

A lost private key means that installed copies can never be updated again.

## Go back

Migrations only go forward, and an older version refuses a newer database. To go back, install the older
version and restore a backup that it made.
