# Code signing policy

Windows releases of GameUnite will be signed through the SignPath Foundation's program for open-source projects, starting with the first release after `0.5.0`. Until then the Windows installer is not code-signed, and Windows SmartScreen may warn about it (see [Install](README.md#install)).

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

## What is signed

- Only binaries built from this repository by its GitHub Actions release workflow (`.github/workflows/release.yml`), from a `v<version>` tag: the Windows installer (`GameUnite_<version>_x64-setup.exe`) and the `gameunite.exe` it installs.
- Programs that GameUnite downloads or installs (emulators, Legendary, gogdl, cores) are never signed with this certificate: they come from their own projects, under their own signatures and licenses.
- Every signing request is approved by hand, release by release.
- The product name of every signed file is `GameUnite` and its version is the release's version.

macOS builds are signed ad hoc and not notarized; the Android APK is signed with the project's own release key; neither goes through SignPath.

## Team roles

GameUnite has a single maintainer for now, who holds every role:

| Role | Who | Responsibility |
| --- | --- | --- |
| Committers and reviewers | [Wabfall](https://github.com/Wabfall) | Changes reach `main` through pull requests with the required CI checks green; contributions from anyone else are reviewed before they are merged. |
| Approvers | [Wabfall](https://github.com/Wabfall) | Approves each signing request after checking that it comes from a release tag of this repository. |

Every team member uses multi-factor authentication on GitHub and on SignPath. This table is updated when someone joins or leaves the team.

## Privacy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it. The one exception enabled by default is the update check at startup, which asks GitHub for the latest release and can be switched off in Settings › About. Everything GameUnite connects to, and what it sends, is listed in the [Privacy](README.md#privacy) section of the README.

## Reporting

To report a signed binary that misbehaves, or a problem with this policy, see [SECURITY.md](SECURITY.md).
