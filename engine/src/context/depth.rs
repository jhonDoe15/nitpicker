use super::{FileUnits, Member, MemberKind, Shape, Type, TypeKind, Visibility};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const MIN_INTERFACE_MEMBERS: u32 = 4;
pub const MIN_INTERFACE_COST: u32 = 12;
pub const MIN_BODIES: u32 = 4;
pub const MAX_DEPTH: f64 = 2.0;
pub const MIN_THIN_SHARE: f64 = 0.5;
pub const MIN_PASS_THROUGH_SHARE: f64 = 0.3;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Depth {
    pub package: String,
    pub file: String,
    pub line: usize,
    pub files: u32,
    pub interface_members: u32,
    pub interface: u32,
    pub implementation: u32,
    pub bodies: u32,
    pub thin_bodies: u32,
    pub pass_throughs: u32,
    pub depth: f64,
    pub shallow: bool,
}

#[derive(Default)]
struct Tally {
    files: u32,
    members: u32,
    interface: u32,
    implementation: u32,
    bodies: u32,
    thin: u32,
    pass_throughs: u32,
    widest: Option<(u32, String, usize)>,
}

struct Project<'u> {
    implemented: HashMap<&'u str, HashSet<&'u str>>,
    remote: HashMap<&'u str, HashSet<&'u str>>,
}

fn behaves(member: &Member) -> bool {
    matches!(member.shape, Shape::Body | Shape::PassThrough)
}

impl<'u> Project<'u> {
    fn of(packages: &BTreeMap<&'u str, Vec<&'u FileUnits>>) -> Project<'u> {
        let mut implemented: HashMap<&str, HashSet<&str>> = HashMap::new();
        let mut declared: Vec<(&str, &Type)> = Vec::new();
        for (package, files) in packages {
            for owner in files.iter().flat_map(|units| &units.types) {
                if owner.kind == TypeKind::Interface {
                    declared.push((package, owner));
                } else {
                    implemented
                        .entry(package)
                        .or_default()
                        .extend(owner.supertypes.iter().map(String::as_str));
                }
            }
        }
        let mut remote: HashMap<&str, HashSet<&str>> = HashMap::new();
        for (package, owner) in declared {
            if implemented
                .get(package)
                .is_some_and(|names| names.contains(owner.name.as_str()))
            {
                continue;
            }
            let abstract_members = owner.members.iter().filter(|member| member.is_abstract);
            remote
                .entry(owner.name.as_str())
                .or_default()
                .extend(abstract_members.map(|member| member.name.as_str()));
        }
        Project { implemented, remote }
    }

    fn implements_remote(&self, owner: &Type, member: &Member) -> bool {
        owner.kind != TypeKind::Interface
            && owner.supertypes.iter().any(|name| {
                self.remote
                    .get(name.as_str())
                    .is_some_and(|names| names.contains(member.name.as_str()))
            })
    }

    fn interface_member(&self, package: &str, owner: &Type, member: &Member) -> bool {
        let declared_here = if member.overrides {
            self.implements_remote(owner, member)
        } else {
            !member.is_abstract
                || self
                    .implemented
                    .get(package)
                    .is_some_and(|names| names.contains(owner.name.as_str()))
        };
        owner.visibility == Visibility::Exported
            && !owner.data
            && member.visibility == Visibility::Exported
            && member.kind != MemberKind::Initializer
            && !member.entry
            && behaves(member)
            && declared_here
    }
}

fn body(owner: &Type, member: &Member) -> bool {
    !owner.data
        && matches!(member.kind, MemberKind::Method | MemberKind::Constructor)
        && !member.is_abstract
        && behaves(member)
}

fn add(tally: &mut Tally, project: &Project, package: &str, units: &FileUnits) {
    tally.files += 1;
    let mut families: BTreeMap<(usize, &str, bool), u32> = BTreeMap::new();
    let mut first_line = None;
    for (at, owner) in units.types.iter().enumerate() {
        for member in &owner.members {
            tally.implementation += member.statements;
            if body(owner, member) {
                tally.bodies += 1;
                tally.thin += u32::from(member.statements <= 1);
                tally.pass_throughs += u32::from(member.shape == Shape::PassThrough);
            }
            if project.interface_member(package, owner, member) {
                let key = (at, member.name.as_str(), member.kind == MemberKind::Field);
                let widest = families.entry(key).or_default();
                *widest = (*widest).max(member.parameters);
                first_line.get_or_insert(owner.line);
            }
        }
    }
    let exported_here = families.len() as u32;
    tally.members += exported_here;
    let cost = |((_, _, field), parameters): (&(usize, &str, bool), &u32)| if *field { 1 } else { 1 + parameters };
    tally.interface += families.iter().map(cost).sum::<u32>();
    let line = first_line.unwrap_or(1);
    let wider = tally
        .widest
        .as_ref()
        .is_none_or(|(count, file, _)| exported_here > *count || (exported_here == *count && units.file < *file));
    if wider {
        tally.widest = Some((exported_here, units.file.clone(), line));
    }
}

fn ratio(tally: &Tally) -> f64 {
    if tally.interface == 0 {
        0.0
    } else {
        f64::from(tally.implementation) / f64::from(tally.interface)
    }
}

fn shallow(tally: &Tally) -> bool {
    tally.members >= MIN_INTERFACE_MEMBERS
        && tally.interface >= MIN_INTERFACE_COST
        && tally.bodies >= MIN_BODIES
        && ratio(tally) < MAX_DEPTH
        && f64::from(tally.thin) >= MIN_THIN_SHARE * f64::from(tally.bodies)
        && f64::from(tally.pass_throughs) >= MIN_PASS_THROUGH_SHARE * f64::from(tally.bodies)
}

pub fn depths(files: &[FileUnits], incomplete: &HashSet<String>) -> Vec<Depth> {
    let mut packages: BTreeMap<&str, Vec<&FileUnits>> = BTreeMap::new();
    for units in files {
        packages.entry(units.package.as_str()).or_default().push(units);
    }
    let project = Project::of(&packages);
    packages
        .iter()
        .filter(|(package, _)| !incomplete.contains(**package))
        .map(|(package, members)| {
            let mut tally = Tally::default();
            for units in members {
                add(&mut tally, &project, package, units);
            }
            let shallow = shallow(&tally);
            let depth = (ratio(&tally) * 100.0).round() / 100.0;
            let (_, file, line) = tally.widest.clone().unwrap_or_default();
            Depth {
                package: package.to_string(),
                file,
                line,
                files: tally.files,
                interface_members: tally.members,
                interface: tally.interface,
                implementation: tally.implementation,
                bodies: tally.bodies,
                thin_bodies: tally.thin,
                pass_throughs: tally.pass_throughs,
                depth,
                shallow,
            }
        })
        .collect()
}
