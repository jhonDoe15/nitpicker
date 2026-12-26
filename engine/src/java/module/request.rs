//! The request file of `java-module`: the hand-back file and the families, each with the arguments its own command
//! takes. The flags of a request (`engine::request::PER_REQUEST`, on the arguments or in a `--run` file there) become
//! the family's `Request`; a build-wide setting there must repeat what the command line gave.
use crate::engine::request::{PER_REQUEST, Request};
use crate::engine::settings::{SETTINGS, given};
use serde::Deserialize;
use std::collections::HashMap;

/// The commands a family can be.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    Java,
    Cpd,
    Structure,
    Reuse,
    DesignFacts,
    SpringArch,
}

impl Command {
    pub const ALL: [Command; 6] = [
        Command::Java,
        Command::Cpd,
        Command::Structure,
        Command::Reuse,
        Command::DesignFacts,
        Command::SpringArch,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Command::Java => "java",
            Command::Cpd => "cpd",
            Command::Structure => "java-structure",
            Command::Reuse => "java-reuse",
            Command::DesignFacts => "java-design-facts",
            Command::SpringArch => "spring-arch",
        }
    }

    /// Runs the family as its own command would, in this process.
    pub fn run_alone(self, arguments: &[String], request: Request) {
        match self {
            Command::Java => {
                if let Some((call, only)) = crate::cli::java::prepare(arguments, request) {
                    crate::cli::java::analyze(&call, only.as_deref(), crate::engine::report::Format::given());
                }
            }
            Command::Cpd => crate::java::cpd::run(arguments),
            Command::Structure => crate::java::structure::run(arguments),
            Command::Reuse => crate::cli::java::reuse(arguments),
            Command::DesignFacts => crate::java::design_facts::run(arguments),
            Command::SpringArch => crate::java::spring_arch::run(arguments),
        }
    }
}

pub struct Family {
    pub name: String,
    pub command: Command,
    /// The arguments without the flags of the request and the build-wide settings.
    pub arguments: Vec<String>,
    pub request: Request,
}

pub struct ModuleRequest {
    pub hand_back: String,
    pub families: Vec<Family>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Written {
    hand_back: String,
    families: Vec<WrittenFamily>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenFamily {
    name: String,
    command: String,
    arguments: Vec<String>,
}

/// Reads a request file.
pub fn read(text: &str) -> Result<ModuleRequest, String> {
    let written: Written = serde_json::from_str(text).map_err(|problem| format!("not a module request: {problem}"))?;
    let mut families = Vec::new();
    for family in written.families {
        if families.iter().any(|known: &Family| known.name == family.name) {
            return Err(format!("two families are named {}", family.name));
        }
        let command = Command::ALL
            .into_iter()
            .find(|command| command.name() == family.command);
        let command = command.ok_or_else(|| format!("{}: unknown command {}", family.name, family.command))?;
        let (request, arguments) = split(family.arguments).map_err(|problem| format!("{}: {problem}", family.name))?;
        families.push(Family {
            name: family.name,
            command,
            arguments,
            request,
        });
    }
    Ok(ModuleRequest {
        hand_back: written.hand_back,
        families,
    })
}

/// The request flags and the rest of a family's arguments, after its `--run` files are read.
fn split(arguments: Vec<String>) -> Result<(Request, Vec<String>), String> {
    let mut items = crate::engine::run_file::expanded(arguments)?.into_iter();
    let (mut request, mut rest) = (Request::default(), Vec::new());
    let mut build_wide: HashMap<&'static str, Vec<String>> = HashMap::new();
    while let Some(argument) = items.next() {
        if argument == "--debug" {
            return Err("--debug goes on the command line, before java-module".into());
        }
        if PER_REQUEST.contains(&argument.as_str()) {
            let value = items.next().ok_or_else(|| format!("{argument} needs a value"))?;
            request = request.with(&argument, &value);
        } else if let Some(setting) = SETTINGS.iter().find(|setting| setting.flag == argument) {
            let value = match setting.value {
                Some(_) => items.next().ok_or_else(|| format!("{argument} needs a value"))?,
                None => String::new(),
            };
            build_wide.entry(setting.flag).or_default().push(value);
        } else {
            rest.push(argument);
        }
    }
    for (flag, values) in build_wide {
        if given(flag) != Some(&values) {
            return Err(format!(
                "{flag} differs from the command line: it is the same for every family"
            ));
        }
    }
    Ok((request, rest))
}

/// Refuses the flags of a request on the command line: each family carries its own.
pub fn refuse_request_flags() -> Result<(), String> {
    match PER_REQUEST.iter().find(|flag| given(flag).is_some()) {
        Some(flag) => Err(format!(
            "{flag} is a setting of one family: put it in the family's arguments"
        )),
        None => Ok(()),
    }
}
