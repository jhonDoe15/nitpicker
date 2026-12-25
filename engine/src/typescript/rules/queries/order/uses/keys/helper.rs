//! `keys/helper-filters.mts`: a filter or a value that a function of the project returns.
use super::{Column, Passed, Tables};
use crate::typescript::rules::queries::in_memory::rows::returned_expression;
use crate::typescript::rules::security_values::{is_function_node, static_key, string_value, unwrapped};
use crate::typescript::rules::support::declared::{Answers, Declared, Module, declaration_of, imported_from};
use crate::typescript::rules::support::view::Node;
use std::path::PathBuf;
use std::sync::LazyLock;

const MAX_HELPERS: usize = 4;

/// Whether an imported function only returns something, by the file and the name of the export: reading one parses the
/// file again, and most functions do more.
static READABLE: LazyLock<Answers<(PathBuf, String), bool>> = LazyLock::new(Answers::default);

/// What a call gives to a parameter. `closed` stands for a value that is not known: whether the parts it can come from
/// read no column of a table that can still give several rows. A parameter with neither is not given.
struct Slot<'p, 's> {
    pattern: Node<'p>,
    value: Option<Node<'s>>,
    column: Option<Column>,
    closed: Option<bool>,
}

type Binding = (String, Passed);

/// The arguments with the tables of the call, and the tables of the helper function for its default values.
struct Bindings<'t, 'c, 'a, 's, 'd, 'b, 'p> {
    given: &'t Tables<'c, 'a, 's>,
    own: &'t Tables<'d, 'b, 'p>,
}

/// `passedValue`.
fn passed_value<'s>(tables: &Tables<'_, '_, 's>, node: Node<'s>) -> Passed {
    let target = tables.resolved(node);
    let column = if string_value(Some(target)).is_none() {
        tables.column_of(Some(target))
    } else {
        None
    };
    Passed {
        label: tables.label_of(node).unwrap_or_default(),
        column,
        value: tables.is_value(Some(node)),
        optional: tables.is_optional(node),
        texts: tables.value_texts(Some(target)),
    }
}

fn is_plain(property: Node) -> bool {
    static_key(property).is_some()
}

impl<'s, 'p> Bindings<'_, '_, '_, 's, '_, '_, 'p> {
    fn all_closed(&self, parts: &[Node<'s>]) -> Option<bool> {
        if parts.is_empty() {
            None
        } else {
            Some(parts.iter().all(|part| self.given.is_closed(*part)))
        }
    }

    /// `argumentSlots`.
    fn argument_slot(&self, parameter: Node<'p>, index: usize, arguments: &[Node<'s>]) -> Slot<'p, 's> {
        let open = |pattern, from: usize| Slot {
            pattern,
            value: None,
            column: None,
            closed: self.all_closed(arguments.get(from..).unwrap_or_default()),
        };
        if let Some(rest) = parameter.node("argument").filter(|_| parameter.is("RestElement")) {
            return open(rest, index);
        }
        match arguments
            .iter()
            .position(|argument| argument.is("SpreadElement"))
            .filter(|spread| *spread <= index)
        {
            Some(spread) => open(parameter, spread),
            None => Slot {
                pattern: parameter,
                value: arguments.get(index).copied(),
                column: None,
                closed: None,
            },
        }
    }

    /// `writtenSlot`: the part of an object literal that a property of a pattern takes.
    fn written_slot(&self, pattern: Node<'p>, key: Option<String>, object: Node<'s>) -> Slot<'p, 's> {
        let found = object
            .nodes("properties")
            .into_iter()
            .rev()
            .find(|other| !is_plain(*other) || static_key(*other) == key);
        let known = found.filter(|found| is_plain(*found));
        let closed = found.filter(|_| known.is_none()).map(|_| self.given.is_closed(object));
        Slot {
            pattern,
            value: known.and_then(|known| known.node("value")),
            column: None,
            closed,
        }
    }

    /// `propertySlots`.
    fn property_slots(&self, slot: &Slot<'p, 's>) -> Vec<Slot<'p, 's>> {
        let object = slot
            .value
            .map(|value| self.given.resolved(value))
            .filter(|target| target.is("ObjectExpression"));
        let owner = slot.value.and_then(|value| self.given.label_of(value));
        let closed = self.closed(slot);
        let slots = slot.pattern.nodes("properties").into_iter().filter_map(|property| {
            if property.is("RestElement") {
                return Some(Slot {
                    pattern: property.node("argument")?,
                    value: None,
                    column: None,
                    closed,
                });
            }
            let (pattern, key) = (property.node("value")?, static_key(property));
            if let Some(object) = object {
                return Some(self.written_slot(pattern, key, object));
            }
            let column = owner.clone().map(|owner| Column {
                owner: Some(owner),
                name: key,
            });
            Some(Slot {
                pattern,
                value: None,
                column,
                closed,
            })
        });
        slots.collect()
    }

    fn closed(&self, slot: &Slot<'p, 's>) -> Option<bool> {
        slot.value.map(|value| self.given.is_closed(value)).or(slot.closed)
    }

    /// `defaultSlot`: a default value counts when nothing is given, or when that is not known.
    fn default_bindings(&self, slot: Slot<'p, 's>) -> Vec<Binding> {
        let (Some(pattern), Some(other)) = (slot.pattern.node("left"), slot.pattern.node("right")) else {
            return Vec::new();
        };
        if slot.value.is_none() && slot.closed.is_none() {
            let own = Bindings {
                given: self.own,
                own: self.own,
            };
            return own.of(Slot {
                pattern,
                value: Some(other),
                column: None,
                closed: None,
            });
        }
        let closed = slot.closed.map(|closed| closed && self.own.is_closed(other));
        self.of(Slot {
            pattern,
            closed,
            ..slot
        })
    }

    /// The names that a pattern declares, each with what it stands for.
    fn of(&self, slot: Slot<'p, 's>) -> Vec<Binding> {
        match slot.pattern.kind() {
            "AssignmentPattern" => self.default_bindings(slot),
            "ObjectPattern" => self
                .property_slots(&slot)
                .into_iter()
                .flat_map(|inner| self.of(inner))
                .collect(),
            "ArrayPattern" => {
                let closed = self.closed(&slot);
                let elements = slot.pattern.nodes("elements").into_iter();
                elements
                    .flat_map(|pattern| {
                        self.of(Slot {
                            pattern,
                            value: None,
                            column: None,
                            closed,
                        })
                    })
                    .collect()
            }
            "RestElement" => slot
                .pattern
                .node("argument")
                .map(|pattern| self.of(Slot { pattern, ..slot }))
                .unwrap_or_default(),
            "Identifier" => self.named(slot).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// `passedBy`.
    fn named(&self, slot: Slot<'p, 's>) -> Option<Binding> {
        let name = slot.pattern.name()?.into_owned();
        if let Some(value) = slot.value {
            return Some((name, passed_value(self.given, value)));
        }
        let passed = Passed {
            label: format!("({name})"),
            column: slot.column,
            value: slot.closed?,
            optional: false,
            texts: Vec::new(),
        };
        Some((name, passed))
    }
}

fn inside<'c, 'a, 'p>(
    (tables, call): (&Tables<'c, '_, '_>, Node),
    module: Module<'c, 'a, 'p>,
    passed: Vec<Binding>,
) -> Tables<'c, 'a, 'p> {
    Tables {
        module: Some(module),
        passed,
        depth: tables.depth + 1,
        branches: tables.branches,
        within: format!("{}{} ", tables.within, tables.label_of(call).unwrap_or_default()),
        wanted: tables.wanted.clone(),
        known: tables.known.clone(),
    }
}

/// The function that a declaration stands for, with what it returns when returning it is all the function does.
fn returning<'s>(declared: &Declared<'_, '_, '_, 's>) -> Option<(Node<'s>, Node<'s>)> {
    let helper = declared.called().filter(|helper| is_function_node(*helper))?;
    Some((helper, returned_expression(helper)?))
}

fn is_readable(module: Module, called: Node) -> bool {
    let Some(import) = imported_from(module, called) else {
        return true;
    };
    READABLE.answer(import, || {
        let mut readable = false;
        declaration_of(module, called, &mut |declared| {
            readable = returning(&declared).is_some()
        });
        readable
    })
}

/// `calledPart`: reads what a function of the project returns, when returning it is all the function does.
pub fn read_helper<'s, T>(
    tables: &Tables<'_, '_, 's>,
    call: Node<'s>,
    read: impl FnOnce(&Tables<'_, '_, '_>, Node) -> T,
) -> Option<T> {
    let module = tables.module.filter(|_| tables.depth < MAX_HELPERS)?;
    let called = unwrapped(call.node("callee")?);
    if !is_readable(module, called) {
        return None;
    }
    let arguments = call.nodes("arguments");
    let mut found = None;
    let mut read = Some(read);
    declaration_of(module, called, &mut |declared| {
        let Some(place) = declared.place() else { return };
        let Some((helper, returned)) = returning(&declared) else {
            return;
        };
        let own = inside((tables, call), place, Vec::new());
        let bindings = Bindings {
            given: tables,
            own: &own,
        };
        let slots = helper
            .nodes("params")
            .into_iter()
            .enumerate()
            .map(|(index, parameter)| bindings.argument_slot(parameter, index, &arguments));
        let passed = slots.flat_map(|slot| bindings.of(slot)).collect();
        found = read
            .take()
            .map(|read| read(&inside((tables, call), place, passed), returned));
    });
    found
}
