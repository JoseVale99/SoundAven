# AppImage runtime notices (Linux candidate)

The AppImage embeds the upstream runtime identified by the executable as
`fedfad51acc2860b2916a1eef32ba4a500ff31ef`; its SHA-256 is verified by
`packaging/fetch-runtime.sh`. SoundAven's MIT license does not replace the
licenses of separately distributed third-party components.

- [Exact runtime source and build recipe](https://github.com/AppImage/type2-runtime/tree/fedfad51acc2860b2916a1eef32ba4a500ff31ef) (MIT).
- [libfuse 3.15.0 source](https://github.com/libfuse/libfuse/releases/tag/fuse-3.15.0) (LGPL-2.1; the runtime repo includes its build patch).
- [squashfuse 0.5.2 source](https://github.com/vasi/squashfuse/tree/0.5.2).
- [musl](https://musl.libc.org/releases/musl-1.2.5.tar.gz).
- [zstd 1.5.6](https://github.com/facebook/zstd/tree/v1.5.6) (BSD).
- [zlib 1.3.2](https://github.com/madler/zlib/tree/v1.3.2).
- [mimalloc](https://github.com/microsoft/mimalloc) (MIT).

The exact runtime's build scripts use Alpine 3.21.0 and specify the libfuse
and squashfuse versions above. The zstd and zlib versions were identified in
the pinned binary. The exact Alpine package revisions for musl and mimalloc
were not independently identified; the project-level notices are provided.
The pinned runtime source, libfuse source (with its patch in the runtime tree),
and squashfuse and musl source archives are staged separately for distribution
alongside the AppImage. Consult upstream BUILD.md and the build scripts.
Before public distribution, verify the corresponding source and notices;
do not distribute this candidate without review.
