pub mod reexported;

pub mod sync {
    pub use tokio::sync::Mutex as Shared;
}
