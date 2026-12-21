#!/bin/bash
# Download only when refreshing a missing build cache. Never run an unverified runtime.
set -euo pipefail
mkdir -p target/tools
dst=target/tools/runtime-x86_64
sha=617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46
if [[ ! -f "$dst" ]]; then
    curl -fsSL https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64 -o "$dst.part"
    echo "$sha  $dst.part" | sha256sum -c
    mv "$dst.part" "$dst"
fi
echo "$sha  $dst" | sha256sum -c
