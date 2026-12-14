//! Paths of the tools and files the init needs in the initramfs, generated
//! by build.rs from `runtime-deps`.

include!(concat!(env!("OUT_DIR"), "/runtime_deps.rs"));
