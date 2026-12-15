# Morello GitHub Actions build

The [Morello toolchain workflow](../../../.github/workflows/morello.yml) builds a
stage 2 `x86_64-unknown-linux-gnu` compiler and libraries for both the host and
`aarch64-unknown-freebsd-purecap`. It uploads a `.tar.xz` archive containing the
compiler's `bin` and `lib` directories, including purecap `std`, `test`, and
`getopts` for Chromium. The archive also contains `bin/bindgen` from the
pinned `chromium-cheri/rust-bindgen` revision and the Morello SDK's
`lib/libclang.so*` files.

Register a Linux x86-64 self-hosted GitHub Actions runner with the additional
`morello` label. The runner needs Python 3, a working Rust bootstrap toolchain,
normal Rust build dependencies, and a cheribuild output tree containing
`output/morello-sdk` and `output/rootfs-morello-purecap`. Set the repository
Actions variable `CHERI_HOME` to the absolute path of that cheribuild tree on
the runner. The Morello SDK's LLVM must support the purecap target and
`-morello-bounded-memargs`. The workflow installs the date-pinned
`nightly-2026-02-19` host Rust toolchain to build bindgen. Bindgen is built
from commit `fd6855d71168dc716547832510a11978b5f66965` with Cargo's
`--locked` option.

The workflow runs on pushes and same-repository pull requests targeting
`1.72.1-aapcs-morello`, and can also be started with **Run workflow**.
To run the same build locally:

```sh
CHERI_HOME=/path/to/cheribuild bash src/ci/morello/build-toolchain.sh
```

Pass `--dry-run` to check the bootstrap build graph without compiling.

Extract the uploaded archive into a toolchain directory. Use its `bin/rustc`
and `bin/bindgen` for the Chromium build. Set `CHERI_HOME` to a compatible
cheribuild tree so the purecap linker wrapper can find the SDK and sysroot.
