use crate::java::bytecode::annotations::Annotation;
use crate::java::effects::classes::annotations::{Annotated, internal_name};
use crate::java::effects::classes::index::ClassIndex;

const OF_THE_LANGUAGE: &[&str] = &["java/lang/", "kotlin/"];

pub fn simple(name: &str) -> &str {
    name.trim_end_matches(';')
        .rsplit(['/', '$', '.'])
        .next()
        .unwrap_or(name)
}

pub fn above(index: &ClassIndex, name: &str) -> Vec<Annotation> {
    let header = index.library(name);
    let class = header.as_ref().and_then(|header| header.class());
    let of_the_language = |one: &&Annotation| {
        let name = internal_name(&one.desc);
        OF_THE_LANGUAGE.iter().any(|package| name.starts_with(package))
    };
    class
        .into_iter()
        .flat_map(|class| class.annotations())
        .filter(|one| !of_the_language(one))
        .cloned()
        .collect()
}

pub fn carried<'a>(index: &ClassIndex, own: impl Iterator<Item = &'a Annotation>) -> Vec<String> {
    let mut found: Vec<String> = own.map(|one| internal_name(&one.desc).to_string()).collect();
    let mut next = 0;
    while let Some(name) = found.get(next).cloned() {
        for one in above(index, &name) {
            let name = internal_name(&one.desc);
            if !found.iter().any(|known| known == name) {
                found.push(name.to_string());
            }
        }
        next += 1;
    }
    found
}
