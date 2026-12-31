use super::sources::Source;
use crate::typescript::missing_routes::code::{At, Expr, Modules, Prop};
use std::path::Path;

const EXTENSIONS: [&str; 4] = ["tsx", "ts", "jsx", "js"];

pub struct Config {
    pub base_path: String,
    pub page_extensions: Vec<String>,
    pub sources: Vec<Source>,
    pub is_silent: bool,
}

impl Default for Config {
    fn default() -> Config {
        let page_extensions = EXTENSIONS.map(String::from).to_vec();
        Config {
            base_path: String::new(),
            page_extensions,
            sources: Vec::new(),
            is_silent: false,
        }
    }
}

struct Reader<'m> {
    modules: &'m Modules,
    config: Config,
}

impl Reader<'_> {
    fn text(&self, at: &At) -> Option<String> {
        let found = self.modules.resolve(at, None);
        match &found.value {
            Expr::Str(text) => Some(text.clone()),
            Expr::Join(parts) => parts.iter().map(|part| self.text(&found.with(part))).collect(),
            _ => None,
        }
    }

    fn settings(&mut self, at: &At, depth: usize) -> Option<()> {
        let found = self.modules.resolve(at, None);
        match &found.value {
            _ if depth > 8 => None,
            Expr::Object(props) => {
                for prop in props {
                    match prop {
                        Prop::Pair(key, value) => self.setting(key, &found.with(value))?,
                        Prop::Spread(value) => self.settings(&found.with(value), depth + 1)?,
                        Prop::Computed => return None,
                    }
                }
                Some(())
            }
            Expr::Function(function) => {
                let returns = &found.module.functions[*function].returns;
                if returns.is_empty() {
                    return None;
                }
                returns
                    .iter()
                    .try_for_each(|value| self.settings(&found.with(value), depth + 1))
            }
            Expr::Choice(choice) => {
                self.settings(&found.with(&choice.then), depth + 1)?;
                self.settings(&found.with(&choice.otherwise), depth + 1)
            }
            Expr::Call(callee, args) => self.wrapped(&found, callee, args, depth),
            _ => None,
        }
    }

    fn wrapped(&mut self, at: &At, callee: &Expr, args: &[Expr], depth: usize) -> Option<()> {
        let mut plugin = callee;
        while let Expr::Call(inner, _) | Expr::Member(inner, _) = plugin {
            plugin = inner;
        }
        let of_project = match plugin {
            Expr::Import(source, _) => source.starts_with('.'),
            Expr::Var(index) => matches!(at.module.bindings[*index].value, Expr::Function(_)),
            _ => false,
        };
        if of_project {
            return None;
        }
        for argument in args {
            let found = self.modules.resolve(&at.with(argument), None);
            match found.value {
                Expr::Object(ref props) => {
                    for prop in props {
                        if let Prop::Pair(key, value) = prop
                            && key == "tunnelRoute"
                        {
                            let route = self.text(&found.with(value))?;
                            self.config.sources.push(Source::of(&route)?);
                        }
                    }
                }
                Expr::Import(ref source, _) if source.starts_with('.') => return None,
                _ => {}
            }
        }
        let is_settings = |value: &Expr| matches!(value, Expr::Object(_) | Expr::Function(_) | Expr::Call(..));
        let given: Vec<At> = args
            .iter()
            .map(|argument| self.modules.resolve(&at.with(argument), None))
            .filter(|found| is_settings(&found.value))
            .collect();
        let first = given.first()?;
        self.settings(first, depth + 1)
    }

    fn setting(&mut self, key: &str, value: &At) -> Option<()> {
        match key {
            "rewrites" | "redirects" => self.rules(value, 0),
            "basePath" => {
                self.config.base_path = self.text(value)?.trim_end_matches('/').to_string();
                Some(())
            }
            "output" => (self.text(value)? == "standalone").then_some(()),
            "pageExtensions" => {
                let found = self.modules.resolve(value, None);
                let Expr::Array(listed) = &found.value else { return None };
                let listed: Option<Vec<String>> = listed.iter().map(|each| self.text(&found.with(each))).collect();
                self.config.page_extensions = listed?;
                Some(())
            }
            _ => Some(()),
        }
    }

    fn rules(&mut self, at: &At, depth: usize) -> Option<()> {
        let found = self.modules.resolve(at, None);
        let mut all = |values: &[Expr]| {
            values
                .iter()
                .try_for_each(|each| self.rules(&found.with(each), depth + 1))
        };
        match &found.value {
            _ if depth > 8 => None,
            Expr::Nothing => Some(()),
            Expr::Array(rules) => all(rules),
            Expr::Spread(rules) => self.rules(&found.with(rules), depth + 1),
            Expr::Function(function) => {
                let returns = &found.module.functions[*function].returns;
                if returns.is_empty() { None } else { all(returns) }
            }
            Expr::Choice(choice) => all(&[choice.then.clone(), choice.otherwise.clone()]),
            Expr::Object(props) => {
                let source = props.iter().find_map(|prop| match prop {
                    Prop::Pair(key, value) if key == "source" => Some(value),
                    _ => None,
                });
                match source {
                    Some(source) => {
                        let source = self.text(&found.with(source))?;
                        self.config.sources.push(Source::of(&source)?);
                        Some(())
                    }
                    None => props.iter().try_for_each(|prop| match prop {
                        Prop::Pair(_, value) | Prop::Spread(value) => self.rules(&found.with(value), depth + 1),
                        Prop::Computed => None,
                    }),
                }
            }
            _ => None,
        }
    }
}

pub fn read(modules: &Modules, path: Option<&Path>) -> Config {
    let mut reader = Reader {
        modules,
        config: Config::default(),
    };
    let Some(path) = path else { return reader.config };
    let understood = modules.load(path).and_then(|module| {
        let exported = modules.exported(&module, "default", 0)?;
        reader.settings(&exported, 0)?;
        for (_, property, value) in &module.writes {
            if matches!(
                property.as_str(),
                "rewrites" | "redirects" | "basePath" | "output" | "pageExtensions"
            ) {
                reader.setting(property, &At::new(&module, value))?;
            }
        }
        Some(())
    });
    reader.config.is_silent |= understood.is_none();
    reader.config
}
