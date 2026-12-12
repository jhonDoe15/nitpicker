//! Rules about objects that live as long as the program: caches that grow per item and TypeScript programs built
//! while another is still read.
mod overlapping;
mod per_item;

pub use overlapping::no_overlapping_typescript_programs;
pub use per_item::no_per_item_cache_growth;
