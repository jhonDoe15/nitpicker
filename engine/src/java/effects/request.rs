//! What one run is asked to do: every module of a build, each with the inputs the Java pass gets per module.
use serde::Deserialize;
use std::collections::HashMap;

/// One module: `main` are its class folders, `classpath` its compile class path, `dependency` the class path
/// entries that are built by the same build, `resources` its resource folders.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Module {
    pub id: String,
    pub main: Vec<String>,
    pub classpath: Vec<String>,
    pub dependency: Vec<String>,
    pub resources: Vec<String>,
    pub options: HashMap<String, String>,
    /// Where the module's `effects.json` goes.
    pub output: String,
    /// Where the debug dump of the flow facts goes, when one is wanted.
    pub dump: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Request {
    pub modules: Vec<Module>,
}

/// Java's `String.trim`.
pub fn trim(text: &str) -> &str {
    text.trim_matches(|letter: char| letter <= ' ')
}

impl Module {
    /// The module of an input file of the Java pass: lines `main <folder>`, `classpath <entry>`,
    /// `dependency <entry>`, `resources <folder>` and `option <key>=<value>`.
    pub fn from_input(text: &str) -> Module {
        let mut module = Module::default();
        for line in text.split(['\n', '\r']) {
            let Some((word, value)) = line.split_once(' ') else {
                continue;
            };
            match word {
                "main" => module.main.push(value.to_string()),
                "classpath" => module.classpath.push(value.to_string()),
                "dependency" => module.dependency.push(value.to_string()),
                "resources" => module.resources.push(value.to_string()),
                "option" => {
                    let (key, value) = value.split_once('=').unwrap_or((value, ""));
                    module.options.insert(key.to_string(), value.to_string());
                }
                _ => {}
            }
        }
        module
    }

    pub fn loads(&self) -> impl Iterator<Item = (&str, bool)> {
        let main = self.main.iter().map(|source| (source.as_str(), false));
        main.chain(self.dependency.iter().map(|source| (source.as_str(), true)))
    }

    /// A whole-number option; zero when it is absent or no number.
    pub fn number(&self, key: &str) -> i64 {
        self.options
            .get(key)
            .and_then(|value| trim(value).parse().ok())
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_input_file_of_the_java_pass() {
        let module = Module::from_input(
            "main /a b\nclasspath /c.jar\r\ndependency /d\nresources /r\noption timeBudgetSeconds= 9 \nmain\n\
             option flag\n",
        );
        assert_eq!(
            (
                module.resources.len(),
                module.number("timeBudgetSeconds"),
                module.number("flag"),
                module.number("none")
            ),
            (1, 9, 0, 0)
        );
        assert_eq!(
            (module.main, module.classpath, module.dependency),
            (
                vec!["/a b".to_string()],
                vec!["/c.jar".to_string()],
                vec!["/d".to_string()]
            )
        );
    }
}
