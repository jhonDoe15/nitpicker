//! PMD's `UnnecessaryImport`: imports nothing uses, duplicates, and imports of `java.lang` or the file's own
//! package.
use super::chain::{self, Imports, Tag};
use super::javadoc;
use crate::java::helpers::simple_name;
use crate::java::pmd::coded::ctx::{Ctx, Hit, TYPE_DECLARATIONS};
use crate::java::pmd::coded::hit_saying;
use crate::java::types::expr::Binding;
use crate::java::types::model::flag;

#[derive(Clone)]
pub struct Entry {
    pub node: u32,
    pub name: String,
    pub is_static: bool,
    pub wide: bool,
}

impl Entry {
    fn same(&self, other: &Entry) -> bool {
        self.name == other.name && self.is_static == other.is_static && self.wide == other.wide
    }

    pub fn simple(&self) -> &str {
        if self.wide { "" } else { simple_name(&self.name) }
    }

    /// PMD's `getPackageName`: the imported name for an on-demand import, else the name before the last dot.
    fn package(&self) -> &str {
        if self.wide {
            &self.name
        } else {
            self.name.rsplit_once('.').map_or("", |(owner, _)| owner)
        }
    }
}

/// What a use points at: the class that declares it (none for a top-level class), its package and whether it is
/// static.
pub struct Symbol {
    pub owner: Option<String>,
    pub package: String,
    pub is_static: bool,
}

#[derive(Default)]
pub struct State {
    pub singles: Vec<Entry>,
    pub wide_static: Vec<Entry>,
    pub wide_types: Vec<Entry>,
    java_lang: Vec<Entry>,
    same_package: Vec<Entry>,
}

fn add(list: &mut Vec<Entry>, entry: Entry) -> bool {
    if list.iter().any(|known| known.same(&entry)) {
        return false;
    }
    list.push(entry);
    true
}

impl State {
    /// A use that type resolution could not place marks every import of that name used, or every on-demand
    /// import when none has that name.
    fn failed(&mut self, name: &str, only_static: bool) {
        let before = self.singles.len();
        self.singles
            .retain(|entry| !((!only_static || entry.is_static) && entry.simple() == name));
        if self.singles.len() == before {
            if only_static {
                self.wide_static.clear();
            } else {
                self.wide_types.clear();
            }
        }
    }

    fn used_single(&mut self, name: &str, only_static: bool) {
        self.singles
            .retain(|entry| !((entry.is_static || !only_static) && entry.simple() == name));
    }

    fn used_wide(&mut self, ctx: &Ctx, symbol: &Symbol, only_static: bool) {
        let before = self.wide_types.len();
        self.wide_types
            .retain(|entry| !imports_symbol(ctx, symbol, only_static, entry));
        if self.wide_types.len() == before {
            self.wide_static
                .retain(|entry| !imports_symbol(ctx, symbol, only_static, entry));
        }
    }
}

/// PMD's `importOnDemandImportsSymbol`.
fn imports_symbol(ctx: &Ctx, symbol: &Symbol, only_static: bool, entry: &Entry) -> bool {
    if !entry.is_static && only_static {
        return false;
    }
    let Some(owner) = &symbol.owner else {
        return entry.name == symbol.package;
    };
    if entry.name == *owner {
        return !entry.is_static || symbol.is_static;
    }
    let index = ctx.machine.resolver.index;
    !index.has(&entry.name) || index.is_subtype(owner, &entry.name)
}

/// The symbol of a class: its outer class when it is a member class.
pub fn class_symbol(ctx: &Ctx, class: &str) -> Symbol {
    let index = ctx.machine.resolver.index;
    let info = index.get(class);
    let outer = class
        .rsplit_once('.')
        .map(|(outer, _)| outer.to_string())
        .filter(|outer| index.has(outer));
    Symbol {
        package: info.map_or_else(
            || {
                class
                    .rsplit_once('.')
                    .map_or(String::new(), |(package, _)| package.to_string())
            },
            |info| info.package.clone(),
        ),
        is_static: info.is_some_and(|info| {
            let implicit = info.flags & (flag::ENUM | flag::RECORD | flag::ANNOTATION) != 0 || info.is_interface;
            info.flags & flag::STATIC != 0 || (outer.is_some() && implicit)
        }) || outer
            .as_ref()
            .and_then(|outer| index.get(outer))
            .is_some_and(|outer| outer.is_interface),
        owner: outer,
    }
}

fn member_symbol(ctx: &Ctx, declaring: &str, is_static: bool) -> Symbol {
    let package = ctx
        .machine
        .resolver
        .index
        .get(declaring)
        .map_or_default(|info| info.package.clone());
    Symbol {
        owner: Some(declaring.to_string()),
        package,
        is_static,
    }
}

fn collect(ctx: &Ctx, state: &mut State, out: &mut Vec<Hit>) {
    let package = ctx
        .all("CompilationUnit")
        .first()
        .map_or_default(|unit| ctx.text(*unit, "PackageName"));
    for &import in ctx.all("ImportDeclaration") {
        let entry = Entry {
            node: import,
            name: ctx.text(import, "ImportedName"),
            is_static: ctx.flag(import, "Static"),
            wide: ctx.flag(import, "ImportOnDemand"),
        };
        if package == entry.package() {
            add(&mut state.same_package, entry.clone());
        }
        let list = match (entry.wide, entry.is_static) {
            (true, true) => &mut state.wide_static,
            (true, false) => &mut state.wide_types,
            _ => &mut state.singles,
        };
        if !add(list, entry) {
            out.push(hit_saying(
                import,
                format!("Duplicate import ''{}''", pretty(ctx, import)),
            ));
        }
    }
}

fn pretty(ctx: &Ctx, import: u32) -> String {
    let name = ctx.text(import, "ImportedName");
    if ctx.flag(import, "ImportOnDemand") {
        format!("{name}.*")
    } else {
        name
    }
}

fn java_lang_needed(ctx: &Ctx, imports: &Imports, entry: &Entry) -> bool {
    let mut groups = Vec::new();
    chain::file_types(ctx, imports, entry.simple(), &mut groups);
    match groups.as_slice() {
        [first, second, ..] if first.tag == Tag::Single => second.tag != Tag::JavaLang,
        _ => false,
    }
}

fn class_type(ctx: &Ctx, imports: &Imports, state: &mut State, node: u32) {
    let qualified = ctx.nth(node, 0).is_some_and(|first| ctx.is(first, "ClassType"));
    if qualified || !ctx.text(node, "PackageQualifier").is_empty() || ctx.flag(node, "FullyQualified") {
        return;
    }
    let name = ctx.text(node, "SimpleName");
    let groups = chain::types(ctx, imports, node, &name);
    let Some(first) = groups.first() else { return };
    match first.tag {
        Tag::Single => state.used_single(simple_name(&first.found[0]), false),
        Tag::OnDemand => state.used_wide(ctx, &class_symbol(ctx, &first.found[0]), false),
        _ => {}
    }
}

fn enum_switch(ctx: &Ctx, label: u32) -> bool {
    let switch = ctx
        .ancestors(label)
        .find(|at| matches!(ctx.name(*at), "SwitchStatement" | "SwitchExpression"));
    let tested = switch
        .and_then(|switch| ctx.nth(switch, 0))
        .and_then(|tested| ctx.type_of(tested));
    tested.is_some_and(|kind| {
        ctx.machine
            .resolver
            .index
            .get(&kind.erased().name())
            .is_some_and(|info| info.flags & flag::ENUM != 0)
    })
}

/// The class that declares the field a name reads and whether it is static, from this file or the type model.
fn field_of(ctx: &Ctx, access: u32, name: &str) -> Option<Option<(String, bool)>> {
    if let Some(variable) = ctx.usages().declaration(access) {
        let constant = ctx.parent(variable).is_some_and(|owner| ctx.is(owner, "EnumConstant"));
        if !constant && !ctx.flag(variable, "Field") {
            return Some(None);
        }
        let owner = ctx
            .enclosing(variable, TYPE_DECLARATIONS)
            .and_then(|owner| ctx.class_name(owner))?;
        return Some(Some((owner, constant || ctx.flag(variable, "Static"))));
    }
    let source = ctx.tree.nodes[access as usize].source?;
    match ctx.machine.resolver.binding(source, name)? {
        Binding::Field(_, declaring, field) => Some(Some((declaring.name.clone(), field.flags & flag::STATIC != 0))),
        Binding::Local(_) => Some(None),
    }
}

/// Whether a member of a class is in scope through the classes around a node: declared or inherited there.
fn member_in_scope(ctx: &Ctx, at: u32, declaring: &str) -> bool {
    let index = ctx.machine.resolver.index;
    chain::enclosing_classes(ctx, at)
        .iter()
        .any(|class| index.lineage(class).iter().any(|known| known == declaring))
}

/// Whether a single static import of the name brings in the member of a class.
fn single_imports(ctx: &Ctx, imports: &Imports, name: &str, declaring: &str) -> bool {
    let index = ctx.machine.resolver.index;
    imports.single_static.iter().any(|(_, imported)| {
        simple_name(imported) == name
            && index
                .lineage(chain::owner_of(imported))
                .iter()
                .any(|known| known == declaring)
    })
}

fn variable(ctx: &Ctx, imports: &Imports, state: &mut State, access: u32) {
    let name = ctx.text(access, "Name");
    if ctx
        .parent(access)
        .is_some_and(|label| ctx.is(label, "SwitchLabel") && enum_switch(ctx, label))
    {
        return;
    }
    let Some(found) = field_of(ctx, access, &name) else {
        state.failed(&name, true);
        return;
    };
    let Some((declaring, true)) = found else { return };
    if member_in_scope(ctx, access, &declaring) {
        return;
    }
    if single_imports(ctx, imports, &name, &declaring) {
        state.used_single(&name, true);
    } else {
        state.used_wide(ctx, &member_symbol(ctx, &declaring, true), true);
    }
}

/// Where an unqualified call finds its method: a class around it, a single static import, or an on-demand static
/// import with the class that declares the method and whether it is static.
enum Place {
    Member,
    Single,
    Wide(String, bool),
}

/// The place of a call the type model resolves.
fn resolved_place(ctx: &Ctx, imports: &Imports, call: u32, name: &str) -> Option<Place> {
    let source = ctx.tree.nodes[call as usize].source?;
    let (resolved, _) = ctx.machine.resolver.call_formals(source)?;
    if chain::enclosing_classes(ctx, call).contains(&resolved.receiver.erased().name()) {
        return Some(Place::Member);
    }
    if single_imports(ctx, imports, name, &resolved.declaring) {
        return Some(Place::Single);
    }
    Some(Place::Wide(resolved.declaring, resolved.method.is_static))
}

/// The place of a call the type model gives up on: the first scope with a method of that name that takes that many
/// arguments. Nothing when a class around the call has the name but no such method, or when on-demand imports
/// offer it from several classes.
fn loose_place(ctx: &Ctx, imports: &Imports, call: u32, name: &str) -> Option<Place> {
    let index = ctx.machine.resolver.index;
    let arity = ctx.arguments(call).len();
    let fits = |method: &crate::java::types::model::Method| {
        method.parameters.len() == arity || (method.varargs && arity + 1 >= method.parameters.len())
    };
    for class in chain::enclosing_classes(ctx, call) {
        let methods = index.methods(&class, name);
        if !methods.is_empty() {
            return methods.iter().any(|(_, method)| fits(method)).then_some(Place::Member);
        }
    }
    let statics = |owner: &str| -> Vec<String> {
        index
            .methods(owner, name)
            .into_iter()
            .filter(|(_, method)| method.is_static && fits(method))
            .map(|(class, _)| class.name.clone())
            .collect()
    };
    let single = imports
        .single_static
        .iter()
        .filter(|(_, imported)| simple_name(imported) == name);
    if single
        .clone()
        .any(|(_, imported)| !statics(chain::owner_of(imported)).is_empty())
    {
        return Some(Place::Single);
    }
    if single.count() > 0 {
        return None;
    }
    let mut declaring: Vec<String> = imports
        .on_demand_static
        .iter()
        .flat_map(|(_, imported)| statics(imported))
        .collect();
    declaring.dedup();
    match declaring.as_slice() {
        [only] => Some(Place::Wide(only.clone(), true)),
        _ => None,
    }
}

fn method_call(ctx: &Ctx, imports: &Imports, state: &mut State, call: u32) {
    if ctx.qualifier(call).is_some() {
        return;
    }
    let name = ctx.method_name(call);
    let place = resolved_place(ctx, imports, call, &name).or_else(|| loose_place(ctx, imports, call, &name));
    match place {
        None => state.failed(&name, true),
        Some(Place::Member) => {}
        Some(Place::Single) => state.used_single(&name, true),
        Some(Place::Wide(declaring, is_static)) => {
            state.used_wide(ctx, &member_symbol(ctx, &declaring, is_static), true);
        }
    }
}

pub fn unnecessary_import(ctx: &Ctx, out: &mut Vec<Hit>) {
    let imports = Imports::of(ctx);
    let mut state = State::default();
    collect(ctx, &mut state, out);
    state.java_lang = state
        .singles
        .iter()
        .filter(|entry| entry.package() == "java.lang" && !java_lang_needed(ctx, &imports, entry))
        .cloned()
        .collect();
    for id in 0..ctx.tree.nodes.len() as u32 {
        match ctx.name(id) {
            "ClassType" => class_type(ctx, &imports, &mut state, id),
            "AmbiguousName" => {
                let only_static = !ctx.parent(id).is_some_and(|parent| ctx.is(parent, "ClassType"));
                let name = ctx.text(id, "Name");
                state.failed(name.split('.').next().unwrap_or_default().trim(), only_static);
            }
            "MethodCall" => method_call(ctx, &imports, &mut state, id),
            "VariableAccess" => variable(ctx, &imports, &mut state, id),
            _ => {}
        }
    }
    if javadoc::references(ctx, &mut state) {
        report(ctx, &state, out);
    }
}

fn report(ctx: &Ctx, state: &State, out: &mut Vec<Hit>) {
    let say = |out: &mut Vec<Hit>, entry: &Entry, message: &str| {
        out.push(hit_saying(entry.node, message.replace("{0}", &pretty(ctx, entry.node))));
    };
    for entry in &state.singles {
        say(
            out,
            entry,
            if entry.is_static {
                "Unused static import ''{0}''"
            } else {
                "Unused import ''{0}''"
            },
        );
    }
    for entry in &state.wide_static {
        say(out, entry, "Unused static import ''{0}''");
    }
    for entry in &state.wide_types {
        say(out, entry, "Unused import ''{0}''");
    }
    let reported = |entry: &Entry| {
        [&state.singles, &state.wide_static, &state.wide_types]
            .iter()
            .any(|list| list.iter().any(|known| known.same(entry)))
    };
    for entry in state.java_lang.iter().filter(|entry| !reported(entry)) {
        say(out, entry, "Unnecessary import from the java.lang package ''{0}''");
    }
    for entry in state.same_package.iter().filter(|entry| !reported(entry)) {
        say(out, entry, "Unnecessary import from the current package ''{0}''");
    }
}
