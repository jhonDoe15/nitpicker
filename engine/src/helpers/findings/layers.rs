use crate::helpers::Reach;

const SHARED: &[&str] = &["shared", "common", "core", "util", "utils", "lib", "helpers"];

fn folders(file: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    parts
}

fn common(one: &[&str], other: &[&str]) -> usize {
    one.iter().zip(other).take_while(|(left, right)| left == right).count()
}

pub fn shared_folder(file: &str) -> bool {
    folders(file).iter().any(|folder| SHARED.contains(folder))
}

fn under(node: &str, branch: &[&str], separator: char) -> bool {
    let mut parts = node.split(separator);
    branch.iter().all(|part| parts.next() == Some(part))
}

fn parts<'r>(reach: &'r Reach, file: &'r str) -> Vec<&'r str> {
    match reach.language {
        "java" => reach
            .sources
            .get(file)
            .map_or_else(Vec::new, |source| source.space.split('.').collect()),
        _ => folders(file),
    }
}

fn imports(reach: &Reach, from: &[&str], to: &[&str]) -> bool {
    let separator = if reach.language == "java" { '.' } else { '/' };
    let outside = |one: &str| under(one, from, separator) && !under(one, to, separator);
    reach.imports.crosses(&outside, &|other| under(other, to, separator))
}

fn first<'p, 'a>(parts: &'p [&'a str], count: usize) -> &'p [&'a str] {
    &parts[..parts.len().min(count)]
}

pub fn proper(reach: &Reach, from: &str, to: &str) -> bool {
    let module = |file: &str| reach.modules.owner(file).map(|module| module.dir.as_str());
    if reach.language == "rust" || module(from) != module(to) {
        return true;
    }
    let (here, there) = (parts(reach, from), parts(reach, to));
    let shared = common(&here, &there);
    if shared == there.len() {
        return true;
    }
    let target = first(&there, shared + 1);
    let used = imports(reach, first(&here, shared + 2), target);
    let neutral = SHARED.contains(&there[shared]);
    used && (neutral || !imports(reach, target, first(&here, shared + 1)))
}
