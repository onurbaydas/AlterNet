# Security policy

## Reporting a vulnerability

Report vulnerabilities privately on GitHub:
[Report a vulnerability](https://github.com/onurbaydas/AlterNet/security/advisories/new).
Do not open a public issue.

Please include:

- the version or commit, and the operating system;
- the steps or the input that trigger the problem;
- what an attacker gains, and what they need for it.

Remove passwords, keys and personal data. The report is answered there. Fixes are
published together with a security advisory, which names you if you wish. This is
a volunteer project: there is no guaranteed response time and no reward.

## Supported versions

| Version | Security fixes |
| --- | --- |
| Latest release | yes |
| `main` | yes |
| Older releases, `nightly` builds | no |

As long as there is no release, only `main` is supported.

AlterNet has not been reviewed by an independent party. Do not rely on it where a
failure would put somebody in danger.

## Scope

In scope is everything in this repository, for example:

- forged or replayed records, names or posts that are accepted;
- content that does not match its hash or address;
- access to files, the system or other sites from a site or an app;
- apps that get around their permissions or limits;
- calls of native commands from the content of a site;
- crashes or unlimited use of resources caused by other nodes;
- disclosure of the identity key, of passphrases or of encrypted content;
- connections that bypass Tor, or leaks of what the privacy levels promise to
  hide;
- weaknesses in the build and release process.

Out of scope:

- limitations described in [THREAT_MODEL.md](THREAT_MODEL.md);
- attacks that need control over the user's account or computer;
- vulnerabilities in dependencies without an effect on AlterNet. Known ones are
  listed with reasons in `.cargo/audit.toml`.

Only test with your own nodes and data.
