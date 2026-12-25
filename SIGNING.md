# Signing

Releases are built by GitHub Actions and can be verified without any setup:
`SHA256SUMS` lists all files, and an attestation proves which commit and workflow
they were built from.

```bash
sha256sum --ignore-missing -c SHA256SUMS
gh attestation verify <file> -R onurbaydas/AlterNet
```

Three further signatures are optional. Each one is used if its secrets exist
(repository settings, *Secrets and variables*, *Actions*). Without them the
release is built all the same.

| Purpose | Without it |
| --- | --- |
| Updates | The application cannot update itself. |
| Windows | SmartScreen warns about an unknown publisher. |
| macOS | Gatekeeper refuses the application until the user allows it. |

## Updates

| Secret | Content |
| --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY` | private key |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | its password |

1. Create the key pair:

   ```bash
   cd alternet-browser
   npm run tauri signer generate -- -w ~/.tauri/alternet.key
   ```

2. Put the content of `~/.tauri/alternet.key.pub` into
   `alternet-browser/src-tauri/tauri.conf.json`, as `plugins.updater.pubkey`.
3. Store the private key and the password as secrets:

   ```bash
   gh secret set TAURI_SIGNING_PRIVATE_KEY < ~/.tauri/alternet.key
   gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD
   ```

Keep a copy of the private key and the password offline. Installed applications
only accept updates signed with this key: if it is lost, users have to install the
next version by hand; if it is stolen, somebody else can sign updates.

## Windows

| Secret | Content |
| --- | --- |
| `WINDOWS_CERTIFICATE` | code signing certificate with private key (`.pfx`), as base64 |
| `WINDOWS_CERTIFICATE_PASSWORD` | password of the `.pfx` file |

```bash
base64 -w0 certificate.pfx | gh secret set WINDOWS_CERTIFICATE
```

## macOS

Needs a membership in the Apple Developer Program and a *Developer ID
Application* certificate.

| Secret | Content |
| --- | --- |
| `APPLE_CERTIFICATE` | certificate with private key (`.p12`), as base64 |
| `APPLE_CERTIFICATE_PASSWORD` | password of the `.p12` file |
| `APPLE_SIGNING_IDENTITY` | name of the certificate, `Developer ID Application: … (TEAMID)` |
| `APPLE_ID` | Apple account used for notarization |
| `APPLE_PASSWORD` | app-specific password of that account |
| `APPLE_TEAM_ID` | team id |
