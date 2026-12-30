//! The conditions that choose by the value of one subject.
use crate::java::design_facts::ast::{Flavor, Id, Kind, Literal, Operator, text};
use crate::java::design_facts::resolve::{Ctx, Project};
use serde_json::{Map, Value, json};
use std::collections::HashSet;

struct Subject {
    id: String,
    text: String,
    enum_type: Option<usize>,
}

impl Subject {
    fn same(&self, other: &Subject) -> bool {
        self.id == other.id && self.text == other.text
    }
}

struct Test {
    subject: Subject,
    constants: Vec<String>,
}

fn decision(subject: &Subject, groups: &[Vec<String>], otherwise: bool, line: usize) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert("subject".to_string(), json!(subject.id));
    map.insert("groups".to_string(), json!(groups));
    map.insert("line".to_string(), json!(line));
    if otherwise {
        map.insert("otherwise".to_string(), json!(true));
    }
    map
}

pub(super) struct Decisions<'a, 'p> {
    pub project: &'a Project<'p>,
    pub ctx: &'a Ctx<'a>,
}

impl Decisions<'_, '_> {
    fn subject(&self, expression: Id) -> Option<Subject> {
        let ast = &self.project.ast;
        let e = ast.unparen(expression);
        if matches!(ast.kind(e), Kind::Literal(_)) {
            return None;
        }
        let compact = || text::source_text(ast, e).replace("this.", "");
        if let Some(ty) = self.project.type_of(Some(e), self.ctx).project()
            && self.project.types[ty].flavor == Flavor::Enum
        {
            return Some(Subject {
                id: self.project.types[ty].id.clone(),
                text: compact(),
                enum_type: Some(ty),
            });
        }
        let field = self.project.field_ref(e, self.ctx)?;
        let id = format!(
            "{}.{}",
            self.project.types[field.owner].id,
            self.project.field_name(field)
        );
        Some(Subject {
            id,
            text: compact(),
            enum_type: None,
        })
    }

    fn constant(&self, expression: Id, subject: &Subject, bare: bool) -> Option<String> {
        let ast = &self.project.ast;
        let e = ast.unparen(expression);
        if let Some(ty) = subject.enum_type {
            let cases = &self.project.types[ty].cases;
            return match ast.kind(e) {
                Kind::Identifier(name) if bare => {
                    (cases.contains(name) && self.ctx.lookup(name).is_none()).then(|| name.clone())
                }
                Kind::Select(base, name) => {
                    let named = cases.contains(name) && self.project.type_name_of(*base, self.ctx) == Some(ty);
                    named.then(|| name.clone())
                }
                _ => None,
            };
        }
        match ast.kind(e) {
            Kind::Unary {
                minus: true, operand, ..
            } => match ast.kind(*operand) {
                Kind::Literal(Literal::Number(value)) => Some(format!("-{value}")),
                _ => None,
            },
            Kind::Literal(Literal::Number(value) | Literal::Character(value) | Literal::Text(value)) => {
                Some(value.clone())
            }
            _ => None,
        }
    }

    fn pair(&self, subject: Id, constant: Id) -> Option<Test> {
        let subject = self.subject(subject)?;
        let constant = self.constant(constant, &subject, false)?;
        Some(Test {
            subject,
            constants: vec![constant],
        })
    }

    fn equality(&self, expression: Id) -> Option<Test> {
        let (left, right) = self.sides(self.project.ast.unparen(expression))?;
        self.pair(left, right).or_else(|| self.pair(right, left))
    }

    fn sides(&self, e: Id) -> Option<(Id, Id)> {
        let ast = &self.project.ast;
        match ast.kind(e) {
            Kind::Binary(Operator::Equal, left, right) => Some((*left, *right)),
            Kind::Invoke { select, arguments, .. } => {
                let Kind::Select(receiver, name) = ast.kind(*select) else {
                    return None;
                };
                if name != "equals" {
                    return None;
                }
                match arguments[..] {
                    [only] => Some((*receiver, only)),
                    [first, second] if text::source_text(ast, *receiver) == "Objects" => Some((first, second)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The one subject a condition of `||` operands compares, with the constants it compares it to.
    fn test(&self, condition: Id, consumed: &mut HashSet<Id>) -> Option<Test> {
        let ast = &self.project.ast;
        let mut operands = Vec::new();
        let mut work = vec![condition];
        while let Some(current) = work.pop() {
            let current = ast.unparen(current);
            if let Kind::Binary(Operator::Or, left, right) = ast.kind(current) {
                consumed.insert(current);
                work.extend([*right, *left]);
            } else {
                operands.push(current);
            }
        }
        let mut merged: Option<Test> = None;
        for operand in operands {
            let mut next = self.equality(operand)?;
            if let Some(before) = merged {
                if !before.subject.same(&next.subject) {
                    return None;
                }
                next.constants.splice(0..0, before.constants);
            }
            merged = Some(next);
        }
        merged
    }

    /// The decisions of an `if` and its `else if` chain: one for each run of tests of one subject.
    pub(super) fn chain(&self, head: Id, tails: &mut HashSet<Id>, consumed: &mut HashSet<Id>) -> Vec<Value> {
        let ast = &self.project.ast;
        let mut elements = Vec::new();
        let mut otherwise = None;
        let mut current = Some(head);
        while let Some(id) = current
            && let Kind::If(condition, _, alternative) = ast.kind(id)
        {
            if id != head {
                tails.insert(id);
            }
            elements.push((id, *condition));
            otherwise = *alternative;
            current = *alternative;
        }
        let tests: Vec<Option<Test>> = elements
            .iter()
            .map(|(_, condition)| self.test(*condition, consumed))
            .collect();
        let mut found = Vec::new();
        let mut index = 0;
        while index < tests.len() {
            let Some(first) = &tests[index] else {
                index += 1;
                continue;
            };
            let mut groups = Vec::new();
            let mut end = index;
            while let Some(Some(test)) = tests.get(end)
                && test.subject.same(&first.subject)
            {
                groups.push(test.constants.clone());
                end += 1;
            }
            let last = end == tests.len() && otherwise.is_some();
            let line = ast.at(elements[index].0).line;
            found.push(Value::Object(decision(&first.subject, &groups, last, line)));
            index = end;
        }
        found
    }

    pub(super) fn disjunction(&self, tree: Id, consumed: &mut HashSet<Id>) -> Option<Value> {
        let test = self.test(tree, consumed)?;
        let line = self.project.ast.at(tree).line;
        Some(Value::Object(decision(&test.subject, &[test.constants], false, line)))
    }

    /// The decision of a `switch` whose labels are all constants of its selector.
    pub(super) fn selection(&self, selector: Id, cases: &[Id], line: usize) -> Option<Value> {
        let ast = &self.project.ast;
        let subject = self.subject(selector)?;
        let (mut groups, mut pending, mut otherwise) = (Vec::new(), Vec::new(), false);
        for case in cases {
            let Kind::Case { rule, labels, body, .. } = ast.kind(*case) else {
                return None;
            };
            otherwise |= labels.is_empty();
            for label in labels {
                match ast.kind(*label) {
                    Kind::DefaultLabel => otherwise = true,
                    Kind::ConstantLabel(constant) => {
                        let e = ast.unparen(*constant);
                        pending.push(match ast.kind(e) {
                            Kind::Literal(Literal::Null) => "null".to_string(),
                            _ => self.constant(e, &subject, true)?,
                        });
                    }
                    _ => return None,
                }
            }
            let falls = !rule && body.is_empty();
            if !falls && !pending.is_empty() {
                groups.push(std::mem::take(&mut pending));
            }
        }
        if !pending.is_empty() {
            groups.push(pending);
        }
        let mut map = decision(&subject, &groups, otherwise, line);
        if cases.iter().any(|case| self.selects(*case)) {
            map.insert("selects".to_string(), json!(true));
        }
        Some(Value::Object(map))
    }

    /// Whether a case does more than throw, leave or answer yes or no.
    fn selects(&self, case: Id) -> bool {
        let ast = &self.project.ast;
        let Kind::Case { rule, body, .. } = ast.kind(case) else {
            return false;
        };
        if !rule && body.is_empty() {
            return false;
        }
        let body = match body[..] {
            [only] => only,
            _ => return true,
        };
        let statement = match ast.kind(body) {
            Kind::Block(statements) if statements.is_empty() => return false,
            Kind::Block(statements) => match statements[..] {
                [only] => only,
                _ => return true,
            },
            _ => body,
        };
        let answer = match ast.kind(statement) {
            Kind::Throw(_) | Kind::Break => return false,
            Kind::Return(Some(value)) | Kind::Yield(value) | Kind::Statement(value) => *value,
            _ => statement,
        };
        !matches!(ast.kind(ast.unparen(answer)), Kind::Literal(Literal::Boolean))
    }
}
