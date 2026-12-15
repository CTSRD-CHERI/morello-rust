#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 2 ]]; then
    echo "Usage: $0 <stage2-toolchain> <morello-sdk-lib-dir>" >&2
    exit 2
fi

stage2=$(cd "$1" && pwd)
sdk_lib=$(cd "$2" && pwd)
repo_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)
host=x86_64-unknown-linux-gnu
bindgen_repo=https://github.com/chromium-cheri/rust-bindgen.git
bindgen_revision=fd6855d71168dc716547832510a11978b5f66965
bindgen_src="$repo_root/build/morello-bindgen-src"
bindgen_target="$repo_root/build/morello-bindgen-target"
host_rust_toolchain=nightly-2026-02-19

test -x "$stage2/bin/rustc"
test -e "$sdk_lib/libclang.so"
rustup run "$host_rust_toolchain" rustc --version

if [[ ! -d "$bindgen_src/.git" ]]; then
    git clone --filter=blob:none --no-checkout "$bindgen_repo" "$bindgen_src"
fi
git -C "$bindgen_src" fetch --depth=1 origin "$bindgen_revision"
git -C "$bindgen_src" -c advice.detachedHead=false checkout --force --detach FETCH_HEAD
git -C "$bindgen_src" clean -fdx
test "$(git -C "$bindgen_src" rev-parse HEAD)" = "$bindgen_revision"

LIBCLANG_PATH="$sdk_lib" cargo +"$host_rust_toolchain" build \
    --locked --release --manifest-path "$bindgen_src/Cargo.toml" \
    --package bindgen-cli --bin bindgen --target "$host" \
    --target-dir "$bindgen_target"

install -m 755 "$bindgen_target/$host/release/bindgen" "$stage2/bin/bindgen"
cp -a "$sdk_lib"/libclang.so* "$stage2/lib/"
"$stage2/bin/bindgen" --version
