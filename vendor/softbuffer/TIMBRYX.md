Timbryx uses a local copy of softbuffer 0.4.8 from crates.io (archive SHA-256
aac18da81ebbf05109ab275b157c22a653bb3c12cf884450179942f81bcbf6c3).
The MIT and Apache-2.0 licenses are included.

The change is confined to src/backends/wayland/mod.rs in buffer_mut. On
KWin 5.24.7 a minimized surface retained two submitted buffers. Waiting on
the event queue stalled the UI until the taskbar restored the surface, so
a tray request could never restore it. Dispatch pending releases and replace
a busy back buffer with a new pool at age zero. Never write into an unreleased
buffer. This can allocate extra shared memory when a compositor falls behind.
Timbryx suspends meter updates while minimized to limit redraws.

When updating the dependency, repeat the minimize, restore from tray, close
and reopen test on KWin 5.24, 5.27 and 6 before removing this patch.
