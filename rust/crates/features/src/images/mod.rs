//! What a VM starts from.

mod add;
mod qcow2;
mod routes;
#[cfg(test)]
mod tests;
mod types;

pub use add::add_image;
pub(crate) use routes::router;
pub(crate) use types::Image;
