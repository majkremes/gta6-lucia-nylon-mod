//! What the nylon needs of VODKA's `larp-shader` (v0.8.1, da4549a): the
//! container ([`dxbc`]), the native programs in it ([`native`]) and the GFX10
//! decoder ([`gfx10`]). The translator is left out: the runner has its own.
//! The files are VODKA's but for their unit tests and, in `native.rs`, two lines: a profiler zone and one
//! of `patched_code` (the replacement of single programs by hash).
#![allow(dead_code)]

pub mod dxbc;
pub mod dxil;
pub mod gfx10;
pub mod native;

pub use dxbc::{Container, FourCC, Part};
pub use dxil::{DxilProgram, ShaderKind, XboxExtras};
pub use native::{HwStage, NativeProgram, ResourceType, RootParam, RootType, UsedResource, native_programs};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ShaderError {
    #[error("not a DXBC container")]
    NotDxbc,
    #[error("malformed shader: {0}")]
    Malformed(&'static str),
    #[error("GFX10 code at {offset:#x}: {reason}")]
    Isa { offset: usize, reason: &'static str },
    /// Valid code the translator cannot handle yet: an opcode name or a construct.
    #[error("GFX10 code at {offset:#x}: {what} is not supported")]
    Unsupported { offset: usize, what: &'static str },
}
