#!/usr/bin/env bash
set -euo pipefail

repo_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)
cd "$repo_root"

if [[ $# -gt 1 || ( $# -eq 1 && $1 != --dry-run ) ]]; then
    echo "Usage: $0 [--dry-run]" >&2
    exit 2
fi
bootstrap_args=()
if [[ $# -eq 1 ]]; then
    bootstrap_args+=(--dry-run)
fi

: "${CHERI_HOME:?Set CHERI_HOME to the cheribuild directory containing output/morello-sdk and output/rootfs-morello-purecap}"
CHERI_HOME=$(cd "$CHERI_HOME" && pwd)
export CHERI_HOME

sdk_bin="$CHERI_HOME/output/morello-sdk/bin"
sysroot="$CHERI_HOME/output/rootfs-morello-purecap"
for tool in clang clang++ ar ranlib llvm-config; do
    test -x "$sdk_bin/$tool" || { echo "Missing Morello SDK tool: $sdk_bin/$tool" >&2; exit 1; }
done
test -d "$sysroot/usr/lib" || { echo "Missing purecap sysroot: $sysroot" >&2; exit 1; }

config=$(mktemp)
trap 'rm -f "$config"' EXIT
python3 - "$config" "$sdk_bin" "$repo_root" <<'PY'
import json
import sys

config, sdk_bin, repo_root = sys.argv[1:]
host = "x86_64-unknown-linux-gnu"
target = "aarch64-unknown-freebsd-purecap"
def value(path):
    return json.dumps(path)

with open(config, "w", encoding="utf-8") as output:
    output.write('profile = "compiler"\nchangelog-seen = 2\n')
    output.write(f'[build]\nhost = ["{host}"]\ntarget = ["{host}", "{target}"]\n')
    output.write('[llvm]\ndownload-ci-llvm = false\n')
    output.write(f'[target.{host}]\n')
    for setting, tool in (("cc", "clang"), ("cxx", "clang++"),
                          ("linker", "clang++"), ("ar", "ar"),
                          ("ranlib", "ranlib"), ("llvm-config", "llvm-config")):
        output.write(f'{setting} = {value(f"{sdk_bin}/{tool}")}\n')
    output.write(f'[target.{target}]\n')
    for setting, tool in (("cc", "clang-morello.sh"),
                          ("cxx", "clang++-morello.sh"),
                          ("linker", "clang-morello.sh")):
        output.write(f'{setting} = {value(f"{repo_root}/{tool}")}\n')
    for setting, tool in (("ar", "ar"), ("ranlib", "ranlib")):
        output.write(f'{setting} = {value(f"{sdk_bin}/{tool}")}\n')
PY

host=x86_64-unknown-linux-gnu
target=aarch64-unknown-freebsd-purecap
./x.py build compiler/rustc --stage 2 --target "$host" --config "$config" "${bootstrap_args[@]}"
./x.py build library/test --stage 2 --target "$host,$target" --config "$config" "${bootstrap_args[@]}"

if [[ $# -eq 1 ]]; then
    exit 0
fi

stage2="build/$host/stage2"
test -x "$stage2/bin/rustc"
for triple in "$host" "$target"; do
    test -n "$(find "$stage2/lib/rustlib/$triple/lib" -maxdepth 1 -name 'libstd-*.rlib' -print -quit)"
done
for crate in test getopts; do
    test -n "$(find "$stage2/lib/rustlib/$target/lib" -maxdepth 1 -name "lib${crate}-*.rlib" -print -quit)"
done

bash src/ci/morello/package-bindgen.sh "$stage2" "$CHERI_HOME/output/morello-sdk/lib"

mkdir -p build/dist
revision=$(git rev-parse HEAD)
archive="build/dist/morello-rust-toolchain-${revision}-linux-x86_64-aarch64-freebsd-purecap.tar.xz"
python3 - "$stage2" "$archive" <<'PYARCHIVE'
from pathlib import Path
import sys
import tarfile

stage2 = Path(sys.argv[1])
archive = Path(sys.argv[2])
# Bootstrap links these paths to its source checkout. They cannot work in
# an installed toolchain and Python's data extraction filter rejects them.
source_links = {
    "morello-rust-toolchain/lib/rustlib/src/rust",
    "morello-rust-toolchain/lib/rustlib/rustc-src/rust",
}


def omit_source_links(member):
    if member.name in source_links:
        return None
    if member.issym() and Path(member.linkname).is_absolute():
        raise ValueError(f"Unexpected absolute link in toolchain: {member.name}")
    return member


with tarfile.open(archive, "w:xz") as output:
    output.add(stage2, arcname="morello-rust-toolchain", recursive=False)
    for directory in ("bin", "lib"):
        output.add(
            stage2 / directory,
            arcname=f"morello-rust-toolchain/{directory}",
            filter=omit_source_links,
        )
PYARCHIVE
echo "Created $archive"
