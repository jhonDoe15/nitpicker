mod java;
mod rust;
mod typescript;

pub use java::java;
pub use rust::rust;
pub use typescript::typescript;

pub struct Case {
    pub name: &'static str,
    pub files: Vec<(String, String)>,
}

pub struct Cases {
    pub copies: Vec<Case>,
    pub expressions: Vec<Case>,
    pub spelled: Vec<Case>,
    pub calls: Vec<(Case, &'static str, &'static str, &'static str)>,
}

pub fn case(name: &'static str, files: &[(&str, &str)]) -> Case {
    Case {
        name,
        files: files
            .iter()
            .map(|(path, text)| (path.to_string(), text.to_string()))
            .collect(),
    }
}
