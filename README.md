# pdfium-render-bundled

A fork of [**`pdfium-render`** by Alastair Carey](https://github.com/ajrcarey/pdfium-render)
that links a statically built [PDFium](https://pdfium.googlesource.com/) instead
of loading a shared library at runtime.

**Upstream comes first.** The Rust bindings, the API, the documentation and
essentially all of the engineering in this crate are Alastair Carey's work.
This fork changes how the library is *linked* and almost nothing about how it is
*used*. If you are choosing a PDF crate, use
[`pdfium-render`](https://crates.io/crates/pdfium-render). If you have a
question about the API, upstream's documentation answers it, because the API is
theirs and unchanged. Bug reports about rendering, text extraction or the
binding layer belong upstream; only linking and packaging issues belong here.

## What is different, and why

`pdfium-render` binds to PDFium dynamically: your program finds `pdfium.dll`,
`libpdfium.so` or `libpdfium.dylib` at runtime, usually beside the executable.
That is a good default — it keeps the crate small, lets a user swap the PDFium
build, and avoids imposing a C++ toolchain on everyone who compiles it.

It is a poor fit for a program distributed as a single self-contained
executable. A loose shared library has to be shipped, installed next to the
binary, code-signed and notarised on macOS, and kept in step with the executable
that loads it — and when any of that goes wrong, the failure arrives at runtime,
in front of a user, as a missing-library error rather than as a build failure in
front of a developer.

This fork:

- links a **static** PDFium at build time, so there is one file to ship, sign
  and install, and a missing or mismatched PDFium is a compile error;
- downloads that library, built and released for each platform, and checks it, so
  no build needs Chromium's toolchain;
- keeps upstream's public API, so switching between the two is a dependency
  change rather than a rewrite.

That is the whole of the difference. It is a packaging decision, not an
improvement — upstream's dynamic linking is the better default for most people,
and this fork exists for the case where it is not.

## Using it

```toml
[dependencies.pdfium-render-bundled]
git = "https://github.com/jowharshamshiri/pdfium-render-bundled"
tag = "vX.Y.Z"  # the newest tag
```

### Where PDFium comes from

`archives.txt` pins a library released by
[pdfium_bundle](https://github.com/jowharshamshiri/pdfium_bundle) for each
platform. The build script downloads the one for its target, refuses it unless
its SHA-256 is the pinned one, and unpacks it into `STATIC_BUNDLES_CACHE_DIR`, or
`static-bundles` in the user's cache folder (`~/Library/Caches`, `~/.cache`,
`%LOCALAPPDATA%`). Every checkout on the machine links that one copy.

It links on the glibc or macOS its `archives.txt` entry names, and newer. A build
it does not fit (an older system, a platform with no archive, or a pinned recipe
whose library is not released yet) says why and builds PDFium from source. With no
network, an archive already unpacked is linked; one that is missing stops the
build, which says what to download and where to put it.

To link a static PDFium of your own, name the directory it is in:

```bash
PDFIUM_STATIC_LIB_PATH=/path/to/pdfium/lib cargo build
```

### Building PDFium from source

```bash
PDFIUM_BUNDLE_FROM_SOURCE=1 cargo build
```

The build script runs the recipe `pdfium-bundle.txt` pins, which downloads some
14 GiB and then compiles. The library is kept for later builds in a directory of
its own, named for what it was built from: beside `PDFIUM_BUNDLE_DIST_DIR` when
that is set, and otherwise in cargo's build directory. No build replaces the
library of another.

On Linux, PDFium is compiled against the sysroot the target's C flags name, as
the crates that compile C with `cc` are:

```bash
CFLAGS_x86_64_unknown_linux_gnu=--sysroot=/path/to/sysroot cargo build
```

A program that links it then runs on that distribution's glibc and newer. The
path is absolute, and one without C library headers stops the build, naming it.

PDFium is C++, so a C++ standard library is linked too: the feature `libc++` or
`libstdc++` says which.

For everything else — rendering pages to bitmaps, extracting text, editing and
creating documents — see
[upstream's documentation](https://docs.rs/pdfium-render/). The API here is
theirs.

## Keeping up with upstream

Upstream moves, and this fork should follow it rather than diverge. The changes
carried here are deliberately narrow — the linking strategy, the build script,
and the dependency metadata — so that merging a new upstream release stays a
small operation. If you find yourself wanting a feature, ask upstream for it
first; a fork that accumulates features is a fork that stops being mergeable.

## Licensing

This crate is a modified version of `pdfium-render`, which is copyright Alastair
Carey and dual-licensed **MIT OR Apache-2.0**. Those terms carry over to this
fork unchanged, and the modifications described above are noted here as
Apache-2.0 §4(b) requires. See `LICENSE.md`.

Note that linking PDFium brings its own obligations. PDFium is BSD 3-Clause and
its tree incorporates third-party libraries — FreeType, libjpeg-turbo,
libopenjpeg, libpng, zlib, Skia, Abseil and others — each under its own terms,
several with attribution requirements of their own. `LICENSE.md` explains this;
the licences of what is in a library are in the `licences/` folder it came with.

This is a pointer, not legal advice.
