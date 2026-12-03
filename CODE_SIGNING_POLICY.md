# Code signing policy

Free code signing provided by SignPath.io, certificate by SignPath Foundation.

This repository publishes one Windows desktop application: `step-feature-inspector.exe`. Signing requests must be limited to release artifacts that are built from this repository's tagged commits and published on the repository's Releases page.

## Roles

- Authors: repository maintainers with write access who prepare releases.
- Reviewers: maintainers who review release pull requests and build changes.
- Approvers: repository owners who approve each SignPath signing request.

Before applying to SignPath Foundation, enable MFA for all GitHub accounts with write access and for the SignPath account. Each signing request must be approved manually by an Approver.

## What is signed

- The Windows installer `step-feature-inspector-setup.exe`.
- When required by the artifact configuration, the Windows executable `step-feature-inspector.exe` inside the release archive.

Artifacts must be produced by the repository's tagged GitHub Actions release workflow. Locally built binaries must not be submitted for signing.

## Privacy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.

The desktop application reads local STEP/STL files, writes local Excel reports, and does not require an account or telemetry service.

## Third-party components

The application includes openly licensed Rust crates and the SolidCore geometry kernel. Their notices are listed in `ATTRIBUTION.md` and `THIRD-PARTY-LICENSES.txt`.
