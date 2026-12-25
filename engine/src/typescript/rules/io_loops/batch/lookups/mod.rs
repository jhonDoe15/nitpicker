//! `lookupSuggestion`: a finder per item becomes one finder per chunk of keys before the loop, into a map by
//! key (`batchLookup`) or a map of lists (`batchGroups`) that the loop reads instead.
mod finders;
pub mod plan;

pub(super) use finders::{extends_client, has_no_middleware};

use super::imports::ImportEdit;
use super::loops::effects::is_always_reached;
use super::loops::invariants::{Repeated, is_invariant};
use super::loops::result_uses::ResultKind;
use super::loops::{LoopCall, result_declarator};
use super::orm::columns::Scalar;
use super::orm::{Orm, OrmCall};
use super::text::{CHUNK, indent_of, is_typescript_file, plural_of};
use super::{Ask, Batch};
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::has_comment_in;
use crate::typescript::rules::support::view::Node;
use plan::{Lookup, Site};

struct Names {
    map: String,
    index: String,
    part: String,
    row: String,
    keys: String,
    group: String,
}

fn scalar_name(scalar: Scalar) -> &'static str {
    match scalar {
        Scalar::String => "string",
        Scalar::Number => "number",
    }
}

fn collect_lines(lookup: &Lookup, names: &Names) -> Vec<String> {
    let Names { row, group, map, .. } = names;
    let at = format!("{row}.{}", lookup.key_name);
    if lookup.kind == ResultKind::Row {
        return vec![format!("{map}.set({at}, {row});")];
    }
    vec![
        format!("const {group} = {map}.get({at});"),
        format!("if ({group} === undefined) {{"),
        format!("  {map}.set({at}, [{row}]);"),
        "} else {".to_string(),
        format!("  {group}.push({row});"),
        "}".to_string(),
    ]
}

impl<'v> Ask<'_, '_, 'v> {
    fn keys_lines(&self, found: &LoopCall, lookup: &Lookup, names: &Names) -> (String, Vec<String>) {
        let iterable = self.source(found.iterable);
        let item = found.item.as_str();
        let identity = lookup.key_expression.is("Identifier");
        let key = self.source(lookup.key_expression);
        let mapped = if identity {
            iterable.to_string()
        } else {
            format!("{iterable}.map(({item}) => {key})")
        };
        let keys = names.keys.clone();
        match lookup.kind {
            ResultKind::Row if identity => (iterable.to_string(), Vec::new()),
            ResultKind::Row => (keys.clone(), vec![format!("const {keys} = {mapped};")]),
            ResultKind::List => (
                keys.clone(),
                vec![format!("const {keys} = Array.from(new Set({mapped}));")],
            ),
        }
    }

    fn block_lines(&self, found: &LoopCall, lookup: &Lookup, names: &Names) -> Vec<String> {
        let (list, mut lines) = self.keys_lines(found, lookup, names);
        let Names {
            map, index, part, row, ..
        } = names;
        let typed = lookup
            .value_type
            .as_ref()
            .filter(|_| is_typescript_file(self.context.file.path));
        let generic = typed
            .map(|value| format!("<{}, {value}>", scalar_name(lookup.key_type)))
            .unwrap_or_default();
        lines.extend([
            format!("const {map} = new Map{generic}();"),
            format!("for (let {index} = 0; {index} < {list}.length; {index} += {CHUNK}) {{"),
            format!("  const {part} = {list}.slice({index}, {index} + {CHUNK});"),
            format!("  for (const {row} of await {}) {{", lookup.call_text(self.text, part)),
        ]);
        lines.extend(
            collect_lines(lookup, names)
                .into_iter()
                .map(|line| format!("    {line}")),
        );
        lines.extend(["  }".to_string(), "}".to_string()]);
        lines
    }

    fn import_plan(&self, site: &Site<'_, 'v>) -> Option<Option<Edit>> {
        if site.orm.orm != Orm::Typeorm {
            return Some(None);
        }
        match self.importing_name(&[site.orm.package.as_str()], "In", &[site.call])? {
            ImportEdit::Present => Some(None),
            ImportEdit::Added(edit) => Some(Some(edit)),
        }
    }

    fn lookup_fix(&self, site: &Site<'_, 'v>, lookup: &Lookup) -> Option<Vec<Edit>> {
        let found = site.found;
        let awaited = site.declarator.node("init");
        let base = site
            .declarator
            .node("id")
            .filter(|id| id.is("Identifier"))
            .and_then(|id| id.name())
            .map(|name| name.into_owned())
            .unwrap_or_default();
        let mut column = lookup.key_name.chars();
        let column = column
            .next()
            .map(|first| first.to_uppercase().chain(column).collect::<String>())
            .unwrap_or_default();
        let picked = self.free_names(
            found.hoist_before,
            [
                &format!("{}By{column}", plural_of(&base)),
                "index",
                "part",
                "row",
                "keys",
                "group",
            ],
        );
        let imported = self.import_plan(site);
        let (awaited, [map, index, part, row, keys, group], imported) = (awaited?, picked?, imported?);
        if has_comment_in(self.context, awaited.start(), awaited.end()) {
            return None;
        }
        let names = Names {
            map,
            index,
            part,
            row,
            keys,
            group,
        };
        let indent = indent_of(self.text, found.hoist_before);
        let block = format!(
            "{}\n{indent}",
            self.block_lines(found, lookup, &names).join(&format!("\n{indent}"))
        );
        let fallback = if lookup.kind == ResultKind::Row { "null" } else { "[]" };
        let read = format!(
            "{}.get({}) ?? {fallback}",
            names.map,
            self.source(lookup.key_expression)
        );
        let mut edits: Vec<Edit> = imported.into_iter().collect();
        edits.extend([
            Edit::insert(found.hoist_before.start(), block),
            Edit::replace(awaited.start(), awaited.end(), read),
        ]);
        Some(edits)
    }

    /// `lookupSuggestion`.
    pub fn lookup_suggestion(&self, call: Node<'v>, orm: &OrmCall<'v>, found: &LoopCall<'v>) -> Option<Batch> {
        let declarator = result_declarator(found, call)?;
        let repeated = Repeated {
            range: found.range,
            body: found.body,
            target: call,
            except: None,
        };
        if !is_invariant(self.scopes, orm.receiver, &repeated) {
            return None;
        }
        let site = Site {
            call,
            found,
            orm,
            repeated,
            declarator,
        };
        let lookup = if orm.orm == Orm::Typeorm {
            self.typeorm_lookup(&site)
        } else {
            self.prisma_lookup(&site)
        };
        let lookup = lookup.filter(|lookup| self.is_read_only_result(declarator, lookup.kind))?;
        let shared = self.is_stored_result(declarator) && !self.has_unique_keys(found.iterable);
        if shared || !is_always_reached(found) {
            return None;
        }
        let edits = self.lookup_fix(&site, &lookup)?;
        Some(Batch {
            message_id: if lookup.kind == ResultKind::Row {
                "batchLookup"
            } else {
                "batchGroups"
            },
            edits,
        })
    }
}
