//! The thin layer over the operating system. Nothing outside this module touches OS types.

#[cfg(windows)]
pub mod windows;
