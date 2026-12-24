//! Follows the classes that handlers take, field by field, and names the rules that validation never gets to.
use super::Findings;
use super::decorators::{Role, is_optional, is_rule, repeats_schema, role};
use super::facts::{Bound, FileFacts};
use super::lookup::{Found, Lookup, Shape, Whole};
use super::signs::Signs;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;

struct Check<'c> {
    lookup: &'c Lookup,
    signs: &'c Signs,
}

/// What becomes of an object in a field.
enum Fate {
    /// Its rules run.
    Checked,
    /// Its rules do not run, and nothing else stops wrong values.
    Skipped(Miss),
    /// It is dropped, refused or checked in a way that cannot be read here.
    Unsure,
}

enum Miss {
    /// Nothing says that validation goes into the object.
    Nested { is_typed: bool },
    /// Nothing says which class to build.
    Typed,
}

/// A stored object: it is often sent as no more than its key, so the rules of its other fields are not meant.
fn is_reference(shape: &Shape) -> bool {
    let whole = shape.fields();
    let needed: Vec<&Whole> = whole
        .iter()
        .filter(|one| !one.field.is_optional && !one.decorators.iter().any(|mark| is_optional(mark)))
        .collect();
    let is_key = |one: &Whole| matches!(one.field.name.as_str(), "id" | "_id" | "uuid");
    let is_ruled = |one: &Whole| one.decorators.iter().any(|mark| is_rule(mark));
    needed.iter().any(|one| is_key(one)) && needed.iter().any(|one| !is_key(one) && is_ruled(one))
}

fn nested_message(whole: &Whole, nested: &Found, is_list: bool, miss: &Miss, signs: &Signs) -> String {
    let (field, class) = (&whole.field.name, &nested.class().name);
    let is_type_import = whole.file.links.imports.get(class).is_some_and(|import| import.is_type);
    let import = if is_type_import { format!(", and import `{class}` without `type`") } else { String::new() };
    match miss {
        Miss::Nested { is_typed } => {
            let each = if is_list { "{ each: true }" } else { "" };
            let typed = if *is_typed { String::new() } else { format!(" and `@Type(() => {class})`{import}") };
            format!(
                "The rules of `{class}` never run for `{field}`: validation goes into a nested object only where \
                 `@ValidateNested` is written, so a request with wrong values in it gets through. Add \
                 `@ValidateNested({each})`{typed}."
            )
        }
        Miss::Typed => {
            let effect = match (signs.strips_unruled, signs.refuses_unruled) {
                (true, true) => "and `forbidNonWhitelisted` refuses every value in it, right or wrong",
                (true, false) => "and `whitelist` drops every value in it, right or wrong",
                (false, _) => "so a request with wrong values in it gets through",
            };
            format!(
                "The rules of `{class}` never run for `{field}`: without `@Type`, the value stays a plain object, on \
                 which `@ValidateNested` finds no rules, {effect}. Add `@Type(() => {class})` from \
                 class-transformer{import}."
            )
        }
    }
}

fn list_message(class: &str) -> String {
    format!(
        "The rules of `{class}` never run here: the type of a list is lost when the code is compiled, so validation \
         does not know what the items are. Read it with `new ParseArrayPipe({{ items: {class} }})`, or take a class \
         whose field holds the list."
    )
}

fn unpiped_message(names: &[&str]) -> String {
    let others = match names.len() {
        1 => String::new(),
        2 => " and 1 other request class".to_string(),
        count => format!(" and {} other request classes", count - 1),
    };
    format!(
        "The rules of `{}`{others} never run: class-validator decorators check nothing by themselves, and this \
         application registers no pipe. Add `app.useGlobalPipes(new ValidationPipe())` after creating the application.",
        names[0]
    )
}

impl Check<'_> {
    /// A class with rules of its own that nothing else in the application checks.
    fn is_ruled(&self, found: &Found) -> bool {
        let shape = self.lookup.shape(found);
        let has_rules = shape.fields().iter().any(|whole| {
            whole.decorators.iter().any(|mark| is_rule(mark) && !(whole.is_schema && repeats_schema(mark)))
        });
        has_rules && !self.is_apart(&shape, found)
    }

    /// The class is stored, or the project calls class-validator for it.
    fn is_apart(&self, shape: &Shape, found: &Found) -> bool {
        shape.sources.iter().any(|source| source.found.class().is_stored)
            || self.signs.by_hand.contains(&found.class().name)
    }

    fn fate(&self, whole: &Whole, is_list: bool) -> Fate {
        let roles: Vec<Role> = whole.decorators.iter().map(|mark| role(mark)).collect();
        let has = |wanted: Role| roles.contains(&wanted);
        let is_unruled = !has(Role::Nested) && !has(Role::Around);
        let is_dropped = (self.signs.keeps_exposed && !has(Role::Exposed))
            || (is_unruled && (self.signs.strips_unruled || self.signs.has_unknown_options));
        if has(Role::Other) || is_dropped {
            Fate::Unsure
        } else if !has(Role::Nested) {
            Fate::Skipped(Miss::Nested { is_typed: has(Role::Typed) })
        } else if has(Role::Typed) || (self.signs.implicit_conversion && !is_list) {
            Fate::Checked
        } else if self.signs.is_strict || self.signs.has_unknown_options {
            Fate::Unsure
        } else {
            Fate::Skipped(Miss::Typed)
        }
    }

    fn walk(&self, start: Vec<Found>, findings: &mut Findings) {
        let mut open = start;
        let mut seen = HashSet::new();
        while let Some(found) = open.pop() {
            let shape = self.lookup.shape(&found);
            if !seen.insert(found.key()) || self.is_apart(&shape, &found) {
                continue;
            }
            for whole in shape.fields() {
                let Some(held) = &whole.field.held else { continue };
                let Some(nested) = self.lookup.class(whole.file, &held.name) else { continue };
                match self.fate(&whole, held.is_list) {
                    Fate::Checked => open.push(nested),
                    Fate::Skipped(miss) if !shape.is_open && self.is_reported(&nested) => {
                        let message = nested_message(&whole, &nested, held.is_list, &miss, self.signs);
                        findings.insert((whole.file.path.clone(), whole.field.place), message);
                    }
                    Fate::Skipped(_) | Fate::Unsure => {}
                }
            }
        }
    }

    fn is_reported(&self, nested: &Found) -> bool {
        self.is_ruled(nested) && !nested.class().is_open && !is_reference(&self.lookup.shape(nested))
    }

    fn list(&self, file: &Rc<FileFacts>, bound: &Bound, found: &Found) -> Option<String> {
        let is_wrapped = || bound.wrappers.iter().any(|wrapper| self.lookup.may_pipe(file, wrapper));
        (self.is_ruled(found) && !is_wrapped()).then(|| list_message(&found.class().name))
    }

    fn unpiped(&self, taken: &[Found], listed: &HashSet<PathBuf>) -> Option<Findings> {
        let mut names: Vec<&str> =
            taken.iter().filter(|found| self.is_ruled(found)).map(|found| found.class().name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        if names.is_empty() {
            return None;
        }
        Some(Findings::from([(self.signs.unpiped_start(listed)?, unpiped_message(&names))]))
    }
}

pub fn findings(lookup: &Lookup, signs: &Signs, listed: &HashSet<PathBuf>) -> Findings {
    let check = Check { lookup, signs };
    let mut findings = Findings::new();
    let (mut piped, mut unpiped) = (Vec::new(), Vec::new());
    for file in &lookup.bound {
        for bound in &file.bound {
            let Some(found) = lookup.class(file, &bound.held.name) else { continue };
            if !bound.has_pipe && !signs.pipes_all() {
                unpiped.push(found);
            } else if !bound.held.is_list {
                piped.push(found);
            } else if let Some(message) = check.list(file, bound, &found) {
                findings.insert((file.path.clone(), bound.place), message);
            }
        }
    }
    check.walk(piped, &mut findings);
    findings.extend(check.unpiped(&unpiped, listed).unwrap_or_default());
    findings
}
