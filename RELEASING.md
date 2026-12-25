# Releasing

A release is built and published by `.github/workflows/release.yml` when a
version tag is pushed.

## Steps

1. Set the version. This changes `Cargo.toml`, `Cargo.lock` and the files of the
   desktop browser, and moves the `[Unreleased]` notes of the changelog into a
   section for the version:

   ```bash
   python3 scripts/bump_version.py 0.2.1
   ```

   If the files already have this version, only the changelog changes.

2. Read the new section of [CHANGELOG.md](CHANGELOG.md), then commit and push.
   Wait until CI has passed.

   ```bash
   git commit -am "Release v0.2.1"
   git push origin main
   ```

3. Tag that commit:

   ```bash
   git tag v0.2.1
   git push origin v0.2.1
   ```

Versions with a suffix, such as `0.3.0-1`, are published as a prerelease. The
suffix has to be a number, because Windows installers (MSI) accept nothing else.

## What the workflow does

1. Checks that the tag matches the version in all files and that the changelog
   has a section for it.
2. Creates a draft release and uploads the packages:

   | File | Content |
   | --- | --- |
   | `*-setup.exe`, `*.msi` | desktop browser for Windows |
   | `*.dmg` | desktop browser for macOS, Apple Silicon and Intel |
   | `*.AppImage`, `*.deb`, `*.rpm` | desktop browser for Linux |
   | `alternet-linux-x86_64.tar.gz`, `alternet-linux-aarch64.tar.gz` | `alternet`, `alternet-node`, files for systemd |
   | `alternet-macos-universal.tar.gz`, `alternet-windows-x86_64.zip` | `alternet`, `alternet-node` |
   | `latest.json`, `*.sig` | updates; only with a signing key, see [SIGNING.md](SIGNING.md) |
   | `alternet.spdx.json` | list of all dependencies |

3. Pushes the Docker image `ghcr.io/onurbaydas/alternet-node` with the tags
   `0.2.1`, `0.2` and `latest` (prereleases only get their own version).
4. Adds `SHA256SUMS` and the attestation, and publishes the release.

If a job fails, the release stays a draft. Repeat the failed jobs on the page of
the run. If the source has to change, delete the draft and the tag and start
again with step 2:

```bash
gh release delete v0.2.1 --cleanup-tag
git tag -d v0.2.1
```

A published version is never replaced; publish a new one instead.

## Nightly builds

`.github/workflows/nightly.yml` builds `main` once a day if it has changed and
replaces the prerelease `nightly`. It can also be started by hand. These builds
have no update packages.
