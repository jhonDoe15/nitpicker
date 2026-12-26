//! `graphql/GraphqlFields.java`: `GraphqlFieldPerParent`, a field resolver of a type the schema lists that does
//! database or remote I/O, once per parent object.
pub mod schema;

use crate::java::bytecode::annotations::{Annotation, Element};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use crate::java::effects::flow::walk::{Ctx, Visitor, Walker};
use crate::java::effects::kinds::summaries::{Sum, Summaries};
use crate::java::effects::kinds::table::{DATABASE, REMOTE};
use crate::java::effects::kinds::targets::Call;
use crate::java::effects::report::Report;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

pub const RULE: &str = "GraphqlFieldPerParent";
const SPRING: &str = "Lorg/springframework/graphql/data/method/annotation/SchemaMapping;";
const DGS: &str = "Lcom/netflix/graphql/dgs/DgsData;";
const ROOTS: &[&str] = &["Query", "Mutation", "Subscription"];
const NOT_PARENTS: &[&str] = &[
    "java/",
    "kotlin/",
    "graphql/",
    "org/dataloader/",
    "org/springframework/security/",
    "org/springframework/graphql/",
];
const NOT_PARENT_ANNOTATIONS: &[&str] = &["Argument", "Arguments", "ContextValue", "LocalContextValue"];

/// The first call of a resolver that reaches database or remote I/O.
struct First<'a> {
    program: &'a Program,
    summaries: &'a Summaries,
    hit: Option<(Call, Sum)>,
}

impl First<'_> {
    fn consider(&mut self, flow: &Rc<MethodFlow>, index: usize, target: &Arc<Member>) {
        if self.hit.is_some() || (&*target.owner == flow.owner_name() && self.program.anonymous(&target.owner)) {
            return;
        }
        let call = Call {
            flow: flow.clone(),
            index,
            target: target.clone(),
        };
        let kinds = self.summaries.at(self.program, &call);
        if kinds.contains(DATABASE) || kinds.contains(REMOTE) {
            self.hit = Some((call, kinds));
        }
    }
}

impl Visitor for First<'_> {
    fn visit(&mut self, flow: &Rc<MethodFlow>, index: usize, call: &Arc<Member>, _ctx: Ctx) {
        self.consider(flow, index, call);
    }

    fn reference(&mut self, flow: &Rc<MethodFlow>, index: usize, target: &Arc<Member>, _ctx: Ctx) {
        self.consider(flow, index, target);
    }
}

/// `GraphqlFields.text`: a text value that is not empty.
fn text(annotation: Option<&Annotation>, name: &str) -> Option<String> {
    match annotations::value(annotation, name)? {
        Element::Text(text) if !text.is_empty() => Some(text.to_string()),
        _ => None,
    }
}

fn marked(lists: &[Vec<Annotation>], position: usize) -> bool {
    let simple = |desc: &str| desc[desc.rfind('/').map_or(0, |slash| slash + 1)..].replace(';', "");
    let list = lists.get(position).map_or(&[][..], Vec::as_slice);
    list.iter()
        .any(|annotation| NOT_PARENT_ANNOTATIONS.contains(&simple(&annotation.desc).as_str()))
}

fn spring_parent(entry: &MethodFlow, mapping: &Annotation) -> Option<String> {
    let named = text(Some(mapping), "typeName").or_else(|| text(entry.owner.class.annotation(SPRING), "typeName"));
    if named.is_some() {
        return named;
    }
    let method = entry.def();
    for (position, argument) in descriptor::arguments(&method.desc).into_iter().enumerate() {
        let Some(kind) = argument.strip_prefix('L').and_then(|rest| rest.strip_suffix(';')) else {
            continue;
        };
        let marked = marked(&method.visible_parameter_annotations, position)
            || marked(&method.invisible_parameter_annotations, position);
        if !marked && !NOT_PARENTS.iter().any(|prefix| kind.starts_with(prefix)) {
            return Some(kind[kind.rfind('/').map_or(0, |slash| slash + 1)..].replace('$', "."));
        }
    }
    None
}

pub fn run(program: &Program, summaries: &Summaries, list_types: Option<&HashSet<String>>, report: &mut Report) {
    let walker = Walker::new(program, false);
    for entry in program.entries().iter() {
        let (spring, dgs) = (entry.def().annotation(SPRING), entry.def().annotation(DGS));
        let parent = match (spring, dgs) {
            (Some(spring), _) => spring_parent(entry, spring),
            (None, Some(dgs)) => text(Some(dgs), "parentType"),
            (None, None) => continue,
        };
        let per_parent = parent
            .as_ref()
            .is_some_and(|parent| list_types.is_some_and(|known| known.contains(parent)));
        if parent.as_deref().is_some_and(|parent| ROOTS.contains(&parent)) || !per_parent {
            continue;
        }
        let mut first = First {
            program,
            summaries,
            hit: None,
        };
        walker.walk(entry, Ctx::NONE, &mut first);
        let Some((call, kinds)) = first.hit else { continue };
        let kind = if kinds.contains(DATABASE) { DATABASE } else { REMOTE };
        let path: Vec<String> = kinds.get(kind).map_or_default(|path| path.to_vec());
        let detail = format!("{}|{}", entry.name(), path.join(">"));
        let framework = if spring.is_some() { "spring" } else { "dgs" };
        let extra = vec![
            ("framework", framework.into()),
            ("parent", parent.unwrap_or_default().into()),
            ("kind", kind.into()),
            ("path", path.into()),
        ];
        report.add(RULE, &call.flow, call.index, detail, extra);
    }
}
