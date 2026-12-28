# Publishing a release

The [release workflow](../.github/workflows/release.yml) builds packages when a
tag matching `v*` is pushed. The tag must match the version in `Cargo.toml`.
The workflow creates a **draft** GitHub release after every platform succeeds.
Review its assets and release notes, then publish the draft in GitHub.

## First release

1. Commit and push the workflow, packaging files, Cargo files and other intended
   changes to the default branch.
2. Set the desired version in `Cargo.toml` and update `Cargo.lock` with Cargo.
3. Create and push a matching tag from that commit. For version 0.3.0

   ```powershell
   git tag v0.3.0
   git push origin v0.3.0
   ```

4. Open Actions → Build release and wait for all jobs. The draft appears under
   Releases when packaging succeeds.
5. Download and test the packages on their respective platforms, review the
   release notes and publish the draft.

Ordinary branch pushes do not create releases. If a tag build fails, fix the
underlying problem and use a new version/tag for a new release candidate.

## Packages

| Platform | Portable | Installer |
|---|---|---|
| Windows x64 | ZIP | Inno Setup EXE |
| macOS Apple Silicon | ZIP containing the app bundle | PKG |
| macOS Intel | ZIP containing the app bundle | PKG |
| Linux x64 | tar.gz | Debian package |

Linux packages are built on Ubuntu 24.04. Portable Linux binaries still require
compatible system libraries and a desktop environment. The Debian package
targets Debian-family systems with compatible library versions.

The workflow produces unsigned packages. Operating systems may display
publisher or application-opening warnings. ThermoRawFileParser is distributed
separately and is not included in any package.
