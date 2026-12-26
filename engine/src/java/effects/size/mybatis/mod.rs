mod narrowing;
mod paging;
mod statements;

use super::sources::{NARROWED, many_type};
use super::{Size, Sizes};
use crate::java::bytecode::code::opcodes::ACONST_NULL;
use crate::java::bytecode::descriptor;
use crate::java::effects::classes::annotations::{self, Annotated};
use crate::java::effects::classes::index::ACC_INTERFACE;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::kinds::summaries;
use paging::Paging;
use regex::Regex;
use statements::{PINNED, Statement, Statements};
use std::sync::LazyLock;

const SELECT: &str = "Lorg/apache/ibatis/annotations/Select;";
const PROVIDER: &str = "Lorg/apache/ibatis/annotations/SelectProvider;";
const ORDER: &str = "${orderByClause}";
const CONDITION: &str = "${criterion.condition}";
static SUBSTITUTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$\{[^}]*\}").expect("pattern"));

#[derive(Default)]
pub(super) struct Mappers {
    statements: Statements,
    paging: Paging,
}

fn open(statement: &Statement) -> bool {
    let safe = |found: regex::Match<'_>| matches!(found.as_str(), CONDITION | ORDER);
    !statement.unresolved
        && !statement.pinned
        && !NARROWED.is_match(&statement.text)
        && SUBSTITUTED.find_iter(&statement.text).all(safe)
}

fn unasked(flow: &MethodFlow, at: usize) -> bool {
    let Some(call) = flow.call(at) else { return false };
    (0..descriptor::argument_count(&call.desc)).all(|position| {
        let terminals = Origins::new(flow).identity(flow.argument(at, position)).terminals;
        !terminals.is_empty()
            && terminals
                .items()
                .iter()
                .all(|from| flow.is(*from as usize, ACONST_NULL))
    })
}

impl Sizes<'_> {
    fn mappers(&self) -> &Mappers {
        self.mappers.get_or_init(|| Mappers {
            statements: Statements::load(&self.roots),
            paging: Paging::of(self.program),
        })
    }

    pub(super) fn mapper(&self, flow: &MethodFlow, at: usize) -> Option<Size> {
        let call = flow.call(at)?;
        let node = self
            .program
            .index
            .node(&call.owner)
            .filter(|node| node.class.access & ACC_INTERFACE != 0)?;
        let (declaring, method) = self.program.declaration(&node.class.name, &call.name, &call.desc)?;
        let def = declaring.method(method);
        if def.code.is_some() {
            return None;
        }
        if def.annotation(PROVIDER).is_some() {
            return Some(Size::Unknown);
        }
        let namespace = declaring.class.name.replace(['/', '$'], ".");
        let mut statements = self.mappers().statements.of(&namespace, &call.name).to_vec();
        let written = annotations::strings(def.annotation(SELECT), "value");
        if !written.is_empty() {
            let text = written.join(" ");
            let conditional = text.contains("<if") || text.contains("<where") || text.contains("<foreach");
            let pinned = PINNED.is_match(&text);
            statements.push(Statement {
                text,
                conditional,
                unresolved: false,
                pinned,
                optional: false,
            });
        }
        if statements.is_empty() {
            return None;
        }
        Some(self.selected(flow, at, &statements))
    }

    fn selected(&self, flow: &MethodFlow, at: usize, statements: &[Statement]) -> Size {
        let Some(call) = flow.call(at) else {
            return Size::Unknown;
        };
        let returned = descriptor::returns(&call.desc);
        let listed = returned.starts_with('[') || returned == "Ljava/util/List;" || returned == "Ljava/util/Set;";
        let keyed = descriptor::arguments(&call.desc)
            .iter()
            .any(|kind| many_type(self, kind) || kind.ends_with("RowBounds;") || kind.ends_with("Page;"));
        let ordered = statements.iter().any(|statement| statement.text.contains(ORDER));
        let asked = statements.iter().any(|statement| statement.optional) && !unasked(flow, at);
        let bounded = !listed
            || asked
            || keyed
            || !statements.iter().all(open)
            || self.narrows(flow, ordered)
            || self.foreign(flow, at, statements);
        if bounded || !self.mappers().paging.open(flow) {
            return Size::Unknown;
        }
        let filtered = statements
            .iter()
            .any(|statement| statement.conditional || statement.text.to_ascii_lowercase().contains("where"));
        Size::data(summaries::label(&call.owner, &call.name, &call.desc), filtered)
    }

    fn foreign(&self, flow: &MethodFlow, at: usize, statements: &[Statement]) -> bool {
        let Some(call) = flow.call(at) else { return true };
        let written = statements.iter().any(|statement| statement.text.contains(CONDITION));
        let kinds = descriptor::arguments(&call.desc);
        written
            && kinds.iter().enumerate().any(|(position, kind)| {
                !kind.starts_with("Ljava/")
                    && kind.starts_with('L')
                    && !Self::built_here(flow, at, flow.argument(at, position))
            })
    }
}
