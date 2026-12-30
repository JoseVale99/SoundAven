# Linux release candidate 0.1.0-rc1

Native source: main commit `0e0462c7c9d39517ff4b25bdfe316f785bfaf70d`.
Build origin: isolated Fedora worktree, linked against Ubuntu 22.04 libraries
(GLIBC maximum symbol requirement 2.35). No Windows driver is included.
This is a locally staged unsigned pre-release, not a GitHub release.

## Verified
- All 49 Rust tests and the Windows/Linux CI for main; website CI also passed.
- RPM, DEB, portable tarball and AppImage all extract the identical ELF binary
  SHA-256 `f7cb0640db3b28cecc9ca022f3bbec1f322fc8a82d276d43c8188d7657b6011e`.
- Ubuntu 22.04, Debian 12, Fedora 43: install, native and portable enumeration,
  four audio-route probes (including unplug/return), Xvfb window, uninstall.
  After these tests, supplementary license notices were added and all the
  regenerated archives were re-extracted and checksummed; the binary is unchanged.
- Runtime notices and the exact pinned AppImage runtime, FUSE and squashfuse
  sources have been staged as a separate companion asset. The project-level
  musl and mimalloc notices are included; exact Alpine revisions remain
  unverified. Review redistribution requirements before public AppImage release.
- The SHA256SUMS manifest is an integrity check, not code signing.

The final staging files are in `target/release-assets/`. The internal package
and executable name remains `timbryx` to preserve existing profile paths.
The package metadata marks 0.1.0-rc1 as a prerelease. The repo remains private;
no public tag, release, visibility change, or installation on the host occurred.
