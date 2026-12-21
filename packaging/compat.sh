#!/bin/bash
# Use Jammy's actual library exports at final link time. Never ship its libc.
set -euo pipefail
mkdir -p target
libs=$(mktemp -d "$PWD/target/jammy.XXXXXX")
container=$(docker run -d --platform linux/amd64 "${JAMMY_IMAGE:-ubuntu:22.04}" sleep 1800)
trap 'docker rm -f "$container" >/dev/null' EXIT
docker exec "$container" bash -ec 'apt-get update && apt-get install -y --no-install-recommends libpipewire-0.3-0'
for lib in libc.so.6 libm.so.6 ld-linux-x86-64.so.2 libpipewire-0.3.so.0; do
    docker cp -L "$container:/usr/lib/x86_64-linux-gnu/$lib" "$libs/$lib"
done
ln -s libc.so.6 "$libs/libc.so"
ln -s libm.so.6 "$libs/libm.so"
ln -s libpipewire-0.3.so.0 "$libs/libpipewire-0.3.so"
# Linking directly against libc.so.6 bypasses the usual libc.so linker script,
# so include the loader explicitly for __tls_get_addr.
cargo rustc --locked --release --bin timbryx -- -L "native=$libs" -C link-arg=-l:ld-linux-x86-64.so.2
