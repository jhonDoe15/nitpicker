mod chains;
mod declared;
mod names;
mod tagged;
mod unions;

use super::model::{ClosedSet, Read, Switch};
use crate::typescript::{ParsedFile, with_parsed};
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, Statement, SwitchStatement, TSEnumMemberName};
use oxc_semantic::{NodeId, Semantic, SemanticBuilder};
use oxc_span::{GetSpan, Span};
use std::collections::HashMap;
use unions::{Known, listed, union};

struct Source<'s, 'a> {
    parsed: &'s ParsedFile<'a>,
    semantic: &'s Semantic<'a>,
    file: &'s str,
}

impl<'a> Source<'_, 'a> {
    fn text(&self, span: Span) -> String {
        self.parsed.text[span.start as usize..span.end as usize].to_string()
    }

    fn sets(&self) -> Vec<ClosedSet> {
        let mut found = Vec::new();
        let (mut lists, mut sets) = (Known::new(), Known::new());
        for node in self.semantic.nodes().iter() {
            if let AstKind::VariableDeclarator(declarator) = node.kind()
                && let Some(name) = declarator.id.get_identifier_name()
                && let Some(texts) = declarator.init.as_ref().and_then(listed)
            {
                lists.insert(name.to_string(), texts);
            }
        }
        let mut add = |name: &str, members: Vec<String>, qualified| {
            let (name, file) = (name.to_string(), self.file.to_string());
            found.push(ClosedSet {
                name,
                members,
                file,
                qualified,
                tag: None,
            });
        };
        // A union may name one that is declared below it.
        for _ in 0..3 {
            for node in self.semantic.nodes().iter() {
                if let AstKind::TSTypeAliasDeclaration(alias) = node.kind()
                    && alias.type_parameters.is_none()
                    && let Some(members) = union(&alias.type_annotation, &lists, &sets)
                {
                    sets.insert(alias.id.name.to_string(), members);
                }
            }
        }
        for (name, members) in sets {
            add(&name, members, false);
        }
        for node in self.semantic.nodes().iter() {
            let AstKind::TSEnumDeclaration(listed) = node.kind() else {
                continue;
            };
            let members = listed.body.members.iter().map(|member| match &member.id {
                TSEnumMemberName::Identifier(name) => name.name.to_string(),
                TSEnumMemberName::String(name) => name.value.as_str().unwrap_or_default().to_string(),
                _ => String::new(),
            });
            add(&listed.id.name, members.collect(), true);
        }
        found
    }

    fn switch(&self, id: NodeId, switch: &SwitchStatement<'a>) -> Option<Switch> {
        let mut found = Switch {
            file: self.file.to_string(),
            ..Switch::default()
        };
        found.value = self.text(switch.discriminant.span());
        found.over = declared::over(self.semantic, &switch.discriminant, 0);
        let mut owners = Vec::new();
        for case in &switch.cases {
            match case.test.as_ref().map(Expression::get_inner_expression) {
                None => {}
                Some(Expression::StringLiteral(text)) => {
                    found.named.push(text.value.as_str()?.to_string());
                    owners.push(None);
                }
                Some(Expression::StaticMemberExpression(member)) => {
                    let Expression::Identifier(owner) = member.object.get_inner_expression() else {
                        return None;
                    };
                    found.named.push(member.property.name.to_string());
                    owners.push(Some(owner.name.to_string()));
                }
                _ => return None,
            }
        }
        if owners.windows(2).any(|pair| pair[0] != pair[1]) {
            return None;
        }
        found.owner = owners.into_iter().next().flatten();
        let at = switch.cases.iter().position(|case| case.test.is_none())?;
        let case = &switch.cases[at];
        found.is_shared = at > 0 && switch.cases[at - 1].consequent.is_empty()
            || case.consequent.is_empty() && at + 1 < switch.cases.len();
        found.line = self.parsed.lines.line(case.span.start) as usize;
        found.column = self.parsed.lines.column_utf16(self.parsed.text, case.span.start) as usize + 1;
        found.fallback = case
            .consequent
            .iter()
            .map(|statement| self.text(statement.span()))
            .collect::<Vec<_>>()
            .join(" ");
        let nodes = self.semantic.nodes();
        let around = nodes.ancestors(id).map(|above| above.kind()).find(|above| {
            matches!(
                above,
                AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) | AstKind::Program(_)
            )
        });
        found.around = around.map(|above| self.text(above.span())).unwrap_or_default();
        let siblings: &[Statement] = match nodes.parent_kind(id) {
            AstKind::FunctionBody(body) => &body.statements,
            AstKind::BlockStatement(block) => &block.body,
            _ => &[],
        };
        let after = siblings.iter().find(|next| next.span().start >= switch.span.end);
        found.after = after.map(|next| self.text(next.span())).unwrap_or_default();
        Some(found)
    }
}

pub fn read(path: &str, file: &str, text: &str) -> Option<Read> {
    with_parsed(path, text, |parsed| {
        if parsed.panicked || !parsed.errors.is_empty() {
            return None;
        }
        let semantic = SemanticBuilder::new()
            .with_build_nodes(true)
            .build(parsed.program)
            .semantic;
        let source = Source {
            parsed,
            semantic: &semantic,
            file,
        };
        let switches = semantic.nodes().iter().filter_map(|node| match node.kind() {
            AstKind::SwitchStatement(switch) => source.switch(node.id(), switch),
            _ => None,
        });
        let names = HashMap::from([(file.to_string(), names::of(parsed, file))]);
        let fields = declared::fields(&semantic, file);
        let mut switches: Vec<Switch> = switches.collect();
        switches.extend(chains::of(&source));
        let mut sets = source.sets();
        sets.extend(tagged::sets(&semantic, file));
        Some(Read {
            switches,
            sets,
            fields,
            names,
        })
    })
}
