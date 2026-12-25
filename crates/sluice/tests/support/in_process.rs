//! The parts of the tests' support that `in_process` takes.

pub mod aws;
pub mod aws_here;
pub mod fake_host;
pub mod folders;
pub mod http;
pub mod kit;

pub use fake_host::*;
pub use folders::*;
pub use kit::*;
