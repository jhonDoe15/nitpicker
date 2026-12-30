//! Definitions that share a name, and which of these groups a family of modules can come from.
use super::bodies::Place;
use rustc_hash::{FxHashMap, FxHashSet};

pub const MIN_MODULES: usize = 3;
pub const MIN_PARTS: usize = 4;
pub const MIN_CODE_PARTS: usize = 2;
const MAX_MODULES: usize = 64;

/// What a definition is compared as.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Group {
    Code,
    Shape,
    Value,
}

impl Group {
    pub fn name(self) -> &'static str {
        match self {
            Group::Code => "code",
            Group::Shape => "shape",
            Group::Value => "value",
        }
    }
}

pub struct Bucket {
    pub group: Group,
    pub key: String,
    pub members: Vec<Place>,
    /// The most members that one module has here.
    most: usize,
}

impl Bucket {
    fn counted(group: Group, key: String, members: Vec<Place>) -> (usize, Bucket) {
        let of_modules = members.chunk_by(|left, right| left.0 == right.0);
        let sizes: Vec<usize> = of_modules.map(<[Place]>::len).collect();
        let most = sizes.iter().copied().max().unwrap_or(0);
        let bucket = Bucket {
            group,
            key,
            members,
            most,
        };
        (sizes.len(), bucket)
    }

    fn modules(&self) -> impl Iterator<Item = usize> {
        self.members
            .chunk_by(|left, right| left.0 == right.0)
            .map(|members| members[0].0)
    }
}

/// The buckets that a family can come from, told by names alone: every module of a family has a member in each bucket
/// the family shares, so a module whose buckets hold too few parts together belongs to none, and a bucket with too few
/// other modules yields none. `named` has the members of one module next to each other; `folders` is by module.
pub fn family_buckets(named: Vec<((Group, String), Place)>, folders: &[&str]) -> Vec<Bucket> {
    let mut places: FxHashMap<(Group, String), usize> = FxHashMap::default();
    let mut grouped: Vec<((Group, String), Vec<Place>)> = Vec::new();
    for (key, place) in named {
        let at = *places.entry(key).or_insert_with_key(|key| {
            grouped.push((key.clone(), Vec::new()));
            grouped.len() - 1
        });
        grouped[at].1.push(place);
    }
    let mut kept: Vec<Bucket> = grouped
        .into_iter()
        .map(|((group, key), members)| Bucket::counted(group, key, members))
        .filter(|(modules, _)| (MIN_MODULES..=MAX_MODULES).contains(modules))
        .map(|(_, bucket)| bucket)
        .collect();
    loop {
        let before = kept.len();
        let mut parts = vec![(0, 0); folders.len()];
        for bucket in &kept {
            for module in bucket.modules() {
                parts[module].0 += bucket.most;
                parts[module].1 += if bucket.group == Group::Code { bucket.most } else { 0 };
            }
        }
        kept.retain(|bucket| {
            let possible = bucket.modules().filter(|module| {
                let (all, code) = parts[*module];
                all >= MIN_PARTS && code >= MIN_CODE_PARTS
            });
            possible.map(|module| folders[module]).collect::<FxHashSet<_>>().len() >= MIN_MODULES
        });
        if kept.len() == before {
            return kept;
        }
    }
}
