//! What the engine asks its caller while it reads a cruise. Only dependency-cruiser can read some files and look up
//! some names, and only Node can run it, so the engine writes a line of questions and reads a line of answers.
use super::walk::Resolution;
use super::walk::dependencies::Dependency;
use super::walk::types::Kind;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, Write};

#[derive(Serialize)]
#[serde(untagged)]
pub enum Question<'q> {
    /// Where the name of this dependency leads.
    Name { file: &'q str, dependency: &'q Dependency },
    /// What the file depends on.
    File(#[serde(serialize_with = "as_file")] &'q str),
}

#[derive(Debug, Deserialize)]
#[serde(from = "Told")]
pub enum Answer {
    Name {
        resolution: Resolution,
        kinds: Vec<Kind>,
    },
    File {
        dependencies: Vec<Dependency>,
    },
    /// dependency-cruiser fails on the name.
    Failed,
}

/// An answer as it is written: the dependencies of a file, or what is told of a name, or neither.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Told {
    dependencies: Option<Vec<Dependency>>,
    resolved: Option<String>,
    core_module: bool,
    could_not_resolve: bool,
    followable: bool,
    dependency_types: Vec<Kind>,
}

impl From<Told> for Answer {
    fn from(told: Told) -> Answer {
        match (told.dependencies, told.resolved) {
            (Some(dependencies), _) => Answer::File { dependencies },
            (None, Some(resolved)) => Answer::Name {
                resolution: Resolution {
                    resolved,
                    core_module: told.core_module,
                    could_not_resolve: told.could_not_resolve,
                    followable: told.followable,
                },
                kinds: told.dependency_types,
            },
            (None, None) => Answer::Failed,
        }
    }
}

pub type Ask<'a> = dyn FnMut(Vec<Question>) -> Result<Vec<Answer>, String> + 'a;

fn as_file<S: serde::Serializer>(file: &str, serializer: S) -> Result<S::Ok, S::Error> {
    use serde::ser::SerializeMap;
    let mut map = serializer.serialize_map(Some(1))?;
    map.serialize_entry("file", file)?;
    map.end()
}

/// Writes the questions to `output` and waits for as many answers on `input`.
pub fn asked(questions: &[Question], input: &mut impl BufRead, output: &mut impl Write) -> Result<Vec<Answer>, String> {
    let line = serde_json::json!({ "questions": questions });
    writeln!(output, "{line}")
        .and_then(|()| output.flush())
        .map_err(|error| format!("nobody to ask: {error}"))?;
    let mut text = String::new();
    input
        .read_line(&mut text)
        .map_err(|error| format!("no answer: {error}"))?;
    let answers: Vec<Answer> = serde_json::from_str(&text).map_err(|error| format!("no answer: {error}"))?;
    if answers.len() == questions.len() {
        Ok(answers)
    } else {
        Err(format!("{} answers to {} questions", answers.len(), questions.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::{Answer, Question, asked};

    #[test]
    fn a_question_is_a_line_and_so_is_its_answer() {
        let mut written = Vec::new();
        let answer = "[{\"dependencies\":[]}]\n";
        let answers = asked(&[Question::File("a.vue")], &mut answer.as_bytes(), &mut written).expect("answers");
        assert!(matches!(&answers[..], [Answer::File { dependencies }] if dependencies.is_empty()));
        assert_eq!(
            String::from_utf8_lossy(&written),
            "{\"questions\":[{\"file\":\"a.vue\"}]}\n"
        );
    }

    #[test]
    fn a_missing_answer_is_an_error() {
        let mut written = Vec::new();
        assert!(asked(&[Question::File("a.vue")], &mut "[]\n".as_bytes(), &mut written).is_err());
        assert!(asked(&[Question::File("a.vue")], &mut "".as_bytes(), &mut written).is_err());
    }

    #[test]
    fn a_name_is_told_with_its_kinds_or_failed() {
        let told = "{\"resolved\":\"a.ts\",\"followable\":true,\"dependencyTypes\":[\"local\"]}";
        let answer: Answer = serde_json::from_str(told).expect("an answer");
        assert!(matches!(answer, Answer::Name { resolution, kinds } if resolution.followable && kinds == ["local"]));
        assert!(matches!(serde_json::from_str("{}"), Ok(Answer::Failed)));
    }
}
