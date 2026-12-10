#!/bin/bash
# Quick and dirty wrapper to call the right clang with the right target and system library path.

ROOT_RELATIVE="$(dirname $0)/.."
ROOT="$(cd "$ROOT_RELATIVE" && pwd -P)"

"$ROOT/bin/clang" --sysroot "$ROOT/rootfs-morello-purecap/" -target aarch64-unknown-freebsd -march=morello -mabi=purecap --start-no-unused-arguments -Xclang -morello-bounded-memargs -Xclang -morello-vararg=new -Wl,--local-caprelocs=elf -cheri-codeptr-relocs -cheri-tgot-tls=compat --end-no-unused-arguments "$@"
