//! Native terminal transports. Linux keeps its batched low-latency reader.
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{read_batch, Pty};

#[cfg(not(target_os = "linux"))]
mod portable;
#[cfg(not(target_os = "linux"))]
pub use portable::{read_batch, Pty};
