`src/arm/asm-offsets.h` from https://github.com/memorysafety/rav1d at tag v1.1.0 (BSD-2-Clause, see
`resources/ThirdPartyNotices/rav1d-BSD-2-Clause.txt`). The crate package on crates.io leaves out
all `*.h` files, so its aarch64 assembly cannot be built without it. `.cargo/config.toml` puts this
folder on `CPATH`, which only the C compiler reads. Remove both when rav1d ships the header.
