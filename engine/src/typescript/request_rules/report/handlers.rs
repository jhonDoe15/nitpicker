//! What becomes of each parameter that a handler takes, under each application that reaches its class.
use super::super::facts::{Bound, FileFacts, Form, Pipe, Transport};
use super::super::lookup::{Found, Lookup};
use super::super::settings::{ForAll, Signs};
use super::applications::Application;
use super::fields::Fields;
use super::{Findings, messages, say};
use crate::behaviours::{self, Answer};
use crate::typescript::nest::applications::Takes;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The behaviour of NestJS by which the pipes of an application leave its websocket gateways alone.
const GATEWAYS: &str = "nestjs/global-pipes-skip-gateways";

/// What a parameter hands to validation.
enum Given {
    Class(Found),
    List,
    /// Nothing of the written type is left in the compiled code.
    Lost(String),
}

struct Taken {
    given: Given,
    /// The classes of the written type that have rules to run.
    names: Vec<String>,
}

/// A parameter, with what stands before its handler.
struct Parameter<'f> {
    file: &'f Rc<FileFacts>,
    bound: &'f Bound,
    taken: Taken,
    has_pipe: bool,
    /// A decorator or a base class may put a pipe of its own before the handler.
    is_wrapped: bool,
}

/// Words a finding from the names of the classes it is about.
type Words = fn(&[&str]) -> String;

/// Classes that are reported together at one call.
type Together = BTreeMap<(PathBuf, (usize, usize)), BTreeSet<String>>;

#[derive(Default)]
struct Calls {
    unpiped: Together,
    connected: Together,
    late: Together,
}

struct Judge<'c> {
    fields: Fields<'c>,
    listed: &'c HashSet<PathBuf>,
    /// The project folder, above which no configuration counts.
    project: &'c Path,
    findings: Findings,
    calls: Calls,
    /// A file that may create an application could not be read.
    is_unclear: bool,
}

impl Judge<'_> {
    /// The classes `names` stand for that have rules, under the name each class has.
    fn ruled(&self, file: &Rc<FileFacts>, names: &[String]) -> Vec<String> {
        let found = names.iter().filter_map(|name| self.fields.lookup.class(file, name));
        let ruled = found.filter(|found| self.fields.is_ruled(found, &self.fields.lookup.shape(found)));
        ruled.map(|found| found.class().name.clone()).collect()
    }

    fn one(&self, file: &Rc<FileFacts>, name: &str, is_nullable: bool) -> Option<Taken> {
        let found = self.fields.lookup.class(file, name)?;
        let names = self.ruled(file, &[name.to_string()]);
        let class = &found.class().name;
        let given = if file.links.imports.get(name).is_some_and(|import| import.is_type) {
            Given::Lost(messages::type_import(class))
        } else if is_nullable && crate::typescript::resolve::strict_null_checks(&file.path, self.project)? {
            Given::Lost(messages::nullish(class))
        } else {
            Given::Class(found)
        };
        Some(Taken { given, names })
    }

    /// None when it cannot be said what the parameter hands on.
    fn taken(&self, file: &Rc<FileFacts>, bound: &Bound) -> Option<Taken> {
        let lost = |names: Vec<String>, message: fn(&str) -> String| {
            let message = message(names.first()?);
            Some(Taken {
                given: Given::Lost(message),
                names,
            })
        };
        match &bound.written.form {
            Form::One(name) => self.one(file, name, bound.written.is_nullable),
            Form::List(name) => Some(Taken {
                given: Given::List,
                names: self.ruled(file, std::slice::from_ref(name)),
            }),
            Form::Extended(names) => lost(self.ruled(file, names), messages::extended),
            Form::Union(names) => {
                let are_classes = names.iter().all(|name| self.fields.lookup.class(file, name).is_some());
                let names = self.ruled(file, names);
                let classes: Vec<&str> = names.iter().map(String::as_str).collect();
                let message = (are_classes && !classes.is_empty()).then(|| messages::union(&classes))?;
                Some(Taken {
                    given: Given::Lost(message),
                    names,
                })
            }
            Form::Mapped(helper, base) => {
                let found = self.fields.lookup.class(file, &base.name)?;
                let shape = self
                    .fields
                    .lookup
                    .taken(&found, base.picked.clone(), base.omitted.clone());
                let class = &found.class().name;
                let given = Given::Lost(messages::mapped(helper, class));
                self.fields.is_ruled(&found, &shape).then(|| Taken {
                    given,
                    names: vec![class.clone()],
                })
            }
        }
    }

    fn list(&mut self, parameter: &Parameter) {
        let (Some(name), false) = (parameter.taken.names.first(), parameter.is_wrapped) else {
            return;
        };
        let (bound, path) = (parameter.bound, parameter.file.path.clone());
        say(
            &mut self.findings,
            path,
            bound.place,
            &bound.subject,
            messages::list(name),
        );
    }

    /// A pipe stands before the handler.
    fn checked(&mut self, parameter: &Parameter, signs: &Signs) {
        match &parameter.taken.given {
            Given::Class(found) => self.fields.walk(found.clone(), signs, &mut self.findings),
            Given::List => self.list(parameter),
            Given::Lost(message) if !parameter.is_wrapped && !parameter.taken.names.is_empty() => {
                let (bound, path) = (parameter.bound, parameter.file.path.clone());
                say(&mut self.findings, path, bound.place, &bound.subject, message.clone());
            }
            Given::Lost(_) => {}
        }
    }

    /// The name to report when no pipe stands before the handler. A list is reported for what a list needs.
    fn unchecked(&mut self, parameter: &Parameter) -> Option<String> {
        if parameter.is_wrapped {
            return None;
        }
        if matches!(parameter.taken.given, Given::List) {
            self.list(parameter);
            return None;
        }
        parameter.taken.names.first().cloned()
    }

    /// No pipe can be said to be missing: a file that creates the application was not read, or the project calls
    /// class-validator itself, which may be for whatever class the handler takes.
    fn may_be_checked(&self, application: &Application) -> bool {
        self.is_unclear || application.signs.calls_validator
    }

    fn at_handler(&mut self, parameter: &Parameter, application: &Application, message: fn(&str) -> String) {
        let Some(name) = self.unchecked(parameter) else { return };
        if self.may_be_checked(application) {
            return;
        }
        let (bound, path) = (parameter.bound, parameter.file.path.clone());
        say(&mut self.findings, path, bound.place, &bound.subject, message(&name));
    }

    /// The application reaches the handler through its own pipes for all, or through none.
    fn under(&mut self, parameter: &Parameter, application: &Application, puts_pipes: bool) {
        match application.signs.for_all(self.listed) {
            _ if parameter.has_pipe => self.checked(parameter, &application.signs),
            ForAll::Nest => self.checked(parameter, &application.signs),
            ForAll::Unknown => {}
            ForAll::Nothing if puts_pipes => self.at_handler(parameter, application, messages::handler),
            ForAll::Nothing => {
                let is_missing = self.unchecked(parameter).is_some() && application.signs.names_no_pipe();
                if is_missing && !self.may_be_checked(application) {
                    let at = (application.file.clone(), application.created.place);
                    self.calls
                        .unpiped
                        .entry(at)
                        .or_default()
                        .extend(parameter.taken.names.iter().cloned());
                }
            }
        }
    }

    /// A message reaches an HTTP application only through the microservices connected to it.
    fn connected(&mut self, parameter: &Parameter, application: &Application, puts_pipes: bool) {
        if parameter.has_pipe {
            return self.checked(parameter, &application.signs);
        }
        for (file, connection) in &application.connections {
            let at = (file.clone(), connection.place);
            let is_late = connection.takes == Takes::Earlier
                && application.signs.registrations < 2
                && !application.signs.provides_pipe
                && application.signs.for_all(self.listed) == ForAll::Nest;
            match connection.takes {
                Takes::Unknown => {}
                Takes::None => {
                    if self.unchecked(parameter).is_some() && !self.may_be_checked(application) {
                        self.calls
                            .connected
                            .entry(at)
                            .or_default()
                            .extend(parameter.taken.names.iter().cloned());
                    }
                }
                _ if is_late => {
                    if self.unchecked(parameter).is_some() && !self.may_be_checked(application) {
                        self.calls
                            .late
                            .entry(at)
                            .or_default()
                            .extend(parameter.taken.names.iter().cloned());
                    }
                }
                _ => self.under(parameter, application, puts_pipes),
            }
        }
    }

    fn judge(&mut self, parameter: &Parameter, application: &Application, puts_pipes: bool) {
        match parameter.bound.transport {
            Transport::Socket if parameter.has_pipe => self.checked(parameter, &application.signs),
            Transport::Socket if behaviours::for_source(GATEWAYS, &parameter.file.path) == Answer::Holds => {
                self.at_handler(parameter, application, messages::gateway);
            }
            Transport::Socket => {}
            Transport::Request if application.created.is_microservice => {
                if parameter.has_pipe {
                    self.checked(parameter, &application.signs);
                }
            }
            Transport::Message if !application.created.is_microservice => {
                self.connected(parameter, application, puts_pipes);
            }
            _ => self.under(parameter, application, puts_pipes),
        }
    }

    fn report_calls(&mut self) {
        let calls = std::mem::take(&mut self.calls);
        let kinds: [(Together, &str, Words); 3] = [
            (calls.unpiped, "application", messages::unpiped),
            (calls.connected, "messages", messages::connected),
            (calls.late, "messages", |names| messages::late(names[0])),
        ];
        for (together, subject, message) in kinds {
            for ((file, place), names) in together {
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                say(&mut self.findings, file, place, subject, message(&names));
            }
        }
    }
}

/// Whether the application puts `ValidationPipe` on single handlers.
fn puts_pipes(lookup: &Lookup, application: &Application) -> bool {
    lookup.bound.iter().any(|file| {
        let has_own = file.piping.iter().any(|class| application.has(&file.path, class));
        let classes = file.classes.keys().filter(|class| application.has(&file.path, class));
        let mut inherits = classes.filter(|class| file.bound.iter().any(|bound| &&bound.owner == class));
        has_own || inherits.any(|class| lookup.inherited(file, class).pipe == Pipe::Nest)
    })
}

pub fn findings(
    lookup: &Lookup,
    applications: &[Application],
    all: &Signs,
    listed: &HashSet<PathBuf>,
    project: &Path,
) -> Findings {
    let fields = Fields {
        lookup,
        by_hand: &all.by_hand,
    };
    let mut judge = Judge {
        fields,
        listed,
        project,
        findings: Findings::new(),
        calls: Calls::default(),
        is_unclear: all.has_unread_calls,
    };
    let piping: Vec<bool> = applications
        .iter()
        .map(|application| puts_pipes(lookup, application))
        .collect();
    for file in &lookup.bound {
        for bound in &file.bound {
            let inherited = lookup.inherited(file, &bound.owner);
            if inherited.pipe == Pipe::Other {
                continue;
            }
            let Some(taken) = judge.taken(file, bound) else {
                continue;
            };
            let is_wrapped = inherited.is_open
                || bound.wrappers.iter().any(|wrapper| lookup.may_pipe(file, wrapper))
                || inherited
                    .wrappers
                    .iter()
                    .any(|(file, wrapper)| lookup.may_pipe(file, wrapper));
            let has_pipe = bound.has_pipe || inherited.pipe == Pipe::Nest;
            let parameter = Parameter {
                file,
                bound,
                taken,
                has_pipe,
                is_wrapped,
            };
            let owners = applications.iter().zip(&piping);
            let owners: Vec<_> = owners.filter(|(one, _)| one.has(&file.path, &bound.owner)).collect();
            if owners.is_empty() {
                if has_pipe || (bound.transport != Transport::Socket && all.pipes_all()) {
                    judge.checked(&parameter, all);
                }
                continue;
            }
            for (application, puts_pipes) in owners {
                judge.judge(&parameter, application, *puts_pipes);
            }
        }
    }
    judge.report_calls();
    judge.findings
}
