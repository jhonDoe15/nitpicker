//! Writes the shown form of a type, as PMD's `TypePrettyPrint`.
use super::super::ctx::Ctx;
use super::super::message::TypePrinter;
use super::{Mark, Shown, ShownClass, class_bounds};

pub fn write(ctx: &Ctx, printer: &mut TypePrinter, shown: &Shown) -> String {
    let mut writer = Writer {
        ctx,
        printer,
        out: String::new(),
    };
    writer.shown(shown);
    writer.out
}

struct Writer<'w, 'm, 'a, 't, 'i> {
    ctx: &'w Ctx<'m, 'a, 't>,
    printer: &'w mut TypePrinter<'i>,
    out: String,
}

impl Writer<'_, '_, '_, '_, '_> {
    fn shown(&mut self, shown: &Shown) {
        match shown {
            Shown::Class(class) => self.class(class),
            Shown::Unresolved(enclosing, name, arguments, marks) => {
                self.outer(enclosing.as_deref());
                self.marks(marks);
                self.out.push('*');
                let simple = name.rsplit('.').next().unwrap_or(name);
                self.out.push_str(if self.printer.qualify { name } else { simple });
                self.arguments(arguments);
            }
            Shown::Variable(name, marks) => {
                self.marks(marks);
                self.printer.variable(name, &mut self.out);
            }
            Shown::Primitive(name, marks) => {
                self.marks(marks);
                self.out.push_str(name);
            }
            Shown::Array(element, marks, varargs) => {
                self.shown(element);
                self.marks(marks);
                self.out.push_str(if *varargs { "..." } else { "[]" });
            }
            Shown::Wildcard(bound, marks) => {
                self.marks(marks);
                self.out.push('?');
                if let Some((lower, bound)) = bound {
                    self.out.push_str(if *lower { " super " } else { " extends " });
                    self.shown(bound);
                }
            }
        }
    }

    fn outer(&mut self, enclosing: Option<&Shown>) {
        if let Some(outer) = enclosing {
            self.shown(outer);
            self.out.push('#');
        }
    }

    fn class(&mut self, class: &ShownClass) {
        self.outer(class.enclosing.as_deref());
        self.marks(&class.marks);
        if class.enclosing.is_some() {
            self.out.push_str(TypePrinter::simple(&class.name));
        } else {
            self.printer.class(&class.name, &[], &mut self.out);
        }
        if class.raw || class.arguments.is_empty() {
            return;
        }
        if class.declared && self.printer.bounds != Some(false) {
            self.printer.bounds = Some(true);
            let bounds = class_bounds(self.ctx, self.printer, &class.name);
            self.printer.known.extend(bounds);
        }
        self.arguments(&class.arguments);
    }

    fn arguments(&mut self, arguments: &[Shown]) {
        if arguments.is_empty() {
            return;
        }
        self.out.push('<');
        for (at, argument) in arguments.iter().enumerate() {
            self.out.push_str(if at > 0 { ", " } else { "" });
            self.shown(argument);
        }
        self.out.push('>');
    }

    fn marks(&mut self, marks: &[Mark]) {
        let mut marks: Vec<&Mark> = marks.iter().collect();
        marks.sort_by_key(|mark| mark.hash);
        marks.dedup_by(|one, other| one.binary == other.binary);
        for mark in marks {
            self.out.push('@');
            self.out.push_str(&mark.simple);
            self.out.push(' ');
        }
    }
}
