//! Rules about cache keys, caches and work rebuilt per call, TypeScript programs, type lookups, worklists and objects
//! rebuilt per call. They all read the ESTree-shaped view.
mod cache_keys;
mod program_lifetimes;
mod rebuilt_work;
mod reuse;
mod type_lookups;
mod worklists;

use super::Rule;

pub const RULES: &[(&str, Rule)] = &[
    ("no-incomplete-cache-key", cache_keys::no_incomplete_cache_key),
    ("no-cache-per-inner-unit", rebuilt_work::no_cache_per_inner_unit),
    (
        "no-scan-per-call-over-fixed-collection",
        rebuilt_work::no_scan_per_call_over_fixed_collection,
    ),
    ("no-per-item-cache-growth", program_lifetimes::no_per_item_cache_growth),
    (
        "no-overlapping-typescript-programs",
        program_lifetimes::no_overlapping_typescript_programs,
    ),
    ("no-depth-only-worklist", worklists::no_depth_only_worklist),
    ("no-shrinking-worklist-join", worklists::no_shrinking_worklist_join),
    ("no-type-lookup-per-node", type_lookups::no_type_lookup_per_node),
    ("reusable-object-per-call", reuse::reusable_object_per_call),
];
