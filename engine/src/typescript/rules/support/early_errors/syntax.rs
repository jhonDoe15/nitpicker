//! Syntax oxc accepts that typescript-estree refuses: its own checks on decorators, modifiers and enum names, the
//! TypeScript scanner's legacy octal and decimal forms, and `await` or `yield` read as a name before `in`,
//! `instanceof` or `**`, where TypeScript reads an operator, decorators on exports that are not classes, `let` or
//! `await` as a `for...in` target, a reserved word naming a type predicate, and the `await` forms in parameters that
//! TypeScript reads as a name. A file with any of them is `!parse`, as ESLint cannot lint it either. The octal and
//! decimal forms are refused in TypeScript and `.mjs` files only: a `.js`, `.cjs` or `.jsx` script may use them, and
//! oxc itself refuses them where such a file is a module or strict.
use oxc_ast::ast::{
    AccessorProperty, ArrowFunctionExpression, AwaitExpression, BinaryExpression, BinaryOperator, BindingPattern,
    Class, Decorator, Expression, ForInStatement, ForOfStatement, ForStatementLeft, FormalParameter,
    FormalParameterRest, FormalParameters, Function, IdentifierReference, JSXAttribute, JSXAttributeValue,
    LabelIdentifier, MethodDefinition, MethodDefinitionKind, NumericLiteral, ObjectProperty, Program,
    PropertyDefinition, PropertyKey, Statement, StaticBlock, StringLiteral, TSEnumMember, TSEnumMemberName,
    TSTypePredicate, TSTypePredicateName,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, Span};
use oxc_syntax::scope::ScopeFlags;
use std::collections::HashSet;

/// What the checks make of a file: linted, refused, or one ESLint reads as a module where oxc read `await` at the
/// top level as a name, so that it has to be parsed again as a module.
pub enum Verdict {
    Linted,
    Refused(String),
    Module,
}

pub fn verdict(program: &Program, text: &str, path: &str) -> Verdict {
    let module =
        !path.to_ascii_lowercase().ends_with(".cjs") || program.body.iter().any(Statement::is_module_declaration);
    let mut check = Check {
        text,
        module,
        script: script_source(path),
        refused: false,
        awaited: false,
        declarations: Vec::new(),
        decorable: HashSet::new(),
        nested: Vec::new(),
        skipped: HashSet::new(),
        functions: Vec::new(),
    };
    check.visit_program(program);
    let mut gap_start = program.hashbang.as_ref().map_or(0, |hashbang| hashbang.span.end) as usize;
    for statement in &program.body {
        let end = statement.span().end as usize;
        let exported = matches!(statement, Statement::ExportAllDeclaration(_))
            || matches!(statement, Statement::ExportNamedDeclaration(_));
        let before = text.get(gap_start..statement.span().start as usize).unwrap_or_default();
        check.refused |= exported && decorated(before);
        gap_start = end;
    }
    match (check.refused, check.awaited) {
        (true, _) => Verdict::Refused("syntax typescript-estree refuses".to_string()),
        (false, true) if program.source_type.is_module() => {
            Verdict::Refused("await read as a name at the top level of a module".to_string())
        }
        (false, true) => Verdict::Module,
        (false, false) => Verdict::Linted,
    }
}

fn script_source(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    [".js", ".cjs", ".jsx"]
        .iter()
        .any(|extension| path.ends_with(extension))
}

struct Check<'t> {
    text: &'t str,
    module: bool,
    /// Whether the file may be a sloppy-mode script, which may write legacy octals.
    script: bool,
    refused: bool,
    /// `await` written as a name at the top level of a module.
    awaited: bool,
    /// For each class being walked, whether it is a class declaration.
    declarations: Vec<bool>,
    /// Parameters of method implementations of class declarations, which may be decorated.
    decorable: HashSet<u32>,
    /// Functions, static blocks and field values being walked: code no longer at the top level of the module.
    nested: Vec<Span>,
    /// Identifiers and strings exempt from a check: shorthand property values and JSX attribute values.
    skipped: HashSet<u32>,
    /// The functions and arrows being walked, innermost last.
    functions: Vec<Scope>,
}

/// What `await` means inside a function being walked: whether its body reads `await` as an operator, whether its
/// parameters are being walked, and whether TypeScript reads `await` in those parameters as a name.
struct Scope {
    awaiting: bool,
    plain: bool,
    in_parameters: bool,
}

impl Check<'_> {
    fn at_top(&self, span: Span) -> bool {
        !self
            .nested
            .iter()
            .any(|nested| nested.start <= span.start && span.end <= nested.end)
    }

    fn top_level_await(&mut self, name: &str, span: Span) {
        self.awaited |= self.module && name == "await" && !self.skipped.contains(&span.start) && self.at_top(span);
    }

    /// The words written before a class member's key, after its decorators: its modifiers.
    fn modifiers(&self, decorators: &[Decorator], span: Span, key: &PropertyKey) -> Vec<&str> {
        let start = decorators.last().map_or(span.start, |decorator| decorator.span.end) as usize;
        let written = self.text.get(start..key.span().start as usize).unwrap_or_default();
        let mut words = Vec::new();
        let mut rest = written;
        while let Some(first) = rest.chars().next() {
            if rest.starts_with("//") {
                rest = rest.find('\n').map_or("", |end| &rest[end..]);
            } else if rest.starts_with("/*") {
                rest = rest[2..].find("*/").map_or("", |end| &rest[end + 4..]);
            } else if first.is_alphabetic() {
                let end = rest.find(|c: char| !c.is_alphanumeric()).unwrap_or(rest.len());
                words.push(&rest[..end]);
                rest = &rest[end..];
            } else {
                rest = &rest[first.len_utf8()..];
            }
        }
        words
    }

    fn nest(&mut self, span: Span, walk: impl FnOnce(&mut Self)) {
        self.nested.push(span);
        walk(self);
        self.nested.pop();
    }
}

/// Whether the text between two statements holds a decorator: an `@` outside its comments.
fn decorated(gap: &str) -> bool {
    let mut rest = gap;
    while let Some(first) = rest.chars().next() {
        if rest.starts_with("//") {
            rest = rest.find('\n').map_or("", |end| &rest[end..]);
        } else if rest.starts_with("/*") {
            rest = rest[2..].find("*/").map_or("", |end| &rest[end + 4..]);
        } else if first == '@' {
            return true;
        } else {
            rest = &rest[first.len_utf8()..];
        }
    }
    false
}

/// Whether TypeScript, reading `await` in the parameters of a function that is not async as a name, cannot go on
/// with the operand that follows it: one on the next line unless it can continue the expression, or on the same line
/// one that cannot.
fn awaited_name_refused(after: &str) -> bool {
    let mut rest = after;
    let mut newline = false;
    loop {
        if rest.starts_with("//") {
            newline = true;
            rest = rest.find('\n').map_or("", |end| &rest[end..]);
        } else if rest.starts_with("/*") {
            let end = rest[2..].find("*/").map_or(rest.len(), |end| end + 4);
            newline |= rest[..end].contains('\n');
            rest = &rest[end..];
        } else if let Some(first) = rest.chars().next().filter(|c| c.is_whitespace()) {
            newline |= first == '\n';
            rest = &rest[first.len_utf8()..];
        } else {
            break;
        }
    }
    let mut chars = rest.chars();
    let first = chars.next();
    if newline {
        let doubled = matches!(first, Some('+' | '-')) && chars.next() == first;
        doubled || !matches!(first, Some('+' | '-' | '(' | '[' | '`' | '<'))
    } else {
        matches!(first, Some('!' | '~' | '{' | '/'))
    }
}

/// Words a type predicate cannot be named by.
const RESERVED: [&str; 35] = [
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "new",
    "null",
    "return",
    "super",
    "switch",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
];

/// A legacy octal or leading-zero decimal: `010`, `08`, `08.5`.
fn leading_zero(written: &str) -> bool {
    let bytes = written.as_bytes();
    bytes.len() > 1 && bytes[0] == b'0' && bytes[1].is_ascii_digit()
}

/// An octal escape or `\8` / `\9` in a string literal as written.
fn octal_escape(written: &str) -> bool {
    let bytes = written.as_bytes();
    let mut at = 0;
    while at + 1 < bytes.len() {
        if bytes[at] == b'\\' {
            let next = bytes[at + 1];
            if (b'1'..=b'9').contains(&next) || next == b'0' && bytes.get(at + 2).is_some_and(u8::is_ascii_digit) {
                return true;
            }
            at += 2;
        } else {
            at += 1;
        }
    }
    false
}

impl<'a> Visit<'a> for Check<'_> {
    fn visit_class(&mut self, it: &Class<'a>) {
        self.declarations.push(it.is_declaration());
        walk::walk_class(self, it);
        self.declarations.pop();
    }

    fn visit_method_definition(&mut self, it: &MethodDefinition<'a>) {
        let modifiers = self.modifiers(&it.decorators, it.span, &it.key);
        self.refused |= modifiers
            .iter()
            .any(|word| matches!(*word, "default" | "readonly" | "in" | "out"));
        self.refused |= it.kind == MethodDefinitionKind::Constructor && !it.decorators.is_empty();
        // A decorated method without a body is an overload, and TypeScript refuses decorators on those.
        self.refused |= !it.decorators.is_empty() && it.value.body.is_none();
        let implemented = it.kind != MethodDefinitionKind::Get && it.value.body.is_some();
        if implemented && self.declarations.last() == Some(&true) {
            let parameters = &it.value.params;
            self.decorable
                .extend(parameters.items.iter().map(|parameter| parameter.span.start));
            self.decorable
                .extend(parameters.rest.iter().map(|rest| rest.span.start));
        }
        walk::walk_method_definition(self, it);
    }

    fn visit_property_definition(&mut self, it: &PropertyDefinition<'a>) {
        let modifiers = self.modifiers(&it.decorators, it.span, &it.key);
        let (default, abstracted) = (modifiers.contains(&"default"), modifiers.contains(&"abstract"));
        self.refused |= default;
        // TypeScript does not take a decorator on an abstract member of a class expression.
        self.refused |= !it.decorators.is_empty() && abstracted && self.declarations.last() == Some(&false);
        match &it.value {
            Some(value) => {
                self.functions.push(Scope {
                    awaiting: false,
                    plain: false,
                    in_parameters: false,
                });
                self.nest(value.span(), |check| walk::walk_property_definition(check, it));
                self.functions.pop();
            }
            None => walk::walk_property_definition(self, it),
        }
    }

    fn visit_accessor_property(&mut self, it: &AccessorProperty<'a>) {
        let modifiers = self.modifiers(&it.decorators, it.span, &it.key);
        let (default, abstracted) = (modifiers.contains(&"default"), modifiers.contains(&"abstract"));
        self.refused |= default;
        self.refused |= !it.decorators.is_empty() && abstracted && self.declarations.last() == Some(&false);
        match &it.value {
            Some(value) => self.nest(value.span(), |check| walk::walk_accessor_property(check, it)),
            None => walk::walk_accessor_property(self, it),
        }
    }

    fn visit_formal_parameter(&mut self, it: &FormalParameter<'a>) {
        self.refused |= !it.decorators.is_empty() && !self.decorable.contains(&it.span.start);
        walk::walk_formal_parameter(self, it);
    }

    fn visit_formal_parameter_rest(&mut self, it: &FormalParameterRest<'a>) {
        self.refused |= !it.decorators.is_empty() && !self.decorable.contains(&it.span.start);
        walk::walk_formal_parameter_rest(self, it);
    }

    fn visit_function(&mut self, it: &Function<'a>, flags: ScopeFlags) {
        self.refused |= it.declare && it.r#async;
        self.functions.push(Scope {
            awaiting: it.r#async,
            plain: !it.r#async,
            in_parameters: false,
        });
        self.nest(it.span, |check| walk::walk_function(check, it, flags));
        self.functions.pop();
    }

    fn visit_arrow_function_expression(&mut self, it: &ArrowFunctionExpression<'a>) {
        // TypeScript refuses an `await` first parameter of an arrow written where `await` is an operator.
        let first = it.params.items.first().is_some_and(
            |parameter| matches!(&parameter.pattern, BindingPattern::BindingIdentifier(name) if name.name == "await"),
        );
        self.refused |= first && self.functions.last().is_some_and(|function| function.awaiting);
        self.functions.push(Scope {
            awaiting: it.r#async,
            plain: !it.r#async,
            in_parameters: false,
        });
        self.nest(it.span, |check| walk::walk_arrow_function_expression(check, it));
        self.functions.pop();
    }

    fn visit_formal_parameters(&mut self, it: &FormalParameters<'a>) {
        let before = self
            .functions
            .last_mut()
            .map(|function| std::mem::replace(&mut function.in_parameters, true));
        walk::walk_formal_parameters(self, it);
        if let (Some(function), Some(before)) = (self.functions.last_mut(), before) {
            function.in_parameters = before;
        }
    }

    fn visit_await_expression(&mut self, it: &AwaitExpression<'a>) {
        if self
            .functions
            .last()
            .is_some_and(|function| function.plain && function.in_parameters)
        {
            self.refused |= awaited_name_refused(
                self.text
                    .get(it.span.start as usize + "await".len()..)
                    .unwrap_or_default(),
            );
        }
        walk::walk_await_expression(self, it);
    }

    fn visit_static_block(&mut self, it: &StaticBlock<'a>) {
        self.functions.push(Scope {
            awaiting: true,
            plain: false,
            in_parameters: false,
        });
        self.nest(it.span, |check| walk::walk_static_block(check, it));
        self.functions.pop();
    }

    fn visit_ts_type_predicate(&mut self, it: &TSTypePredicate<'a>) {
        self.refused |= matches!(
            &it.parameter_name,
            TSTypePredicateName::Identifier(name) if RESERVED.contains(&name.name.as_str())
        );
        walk::walk_ts_type_predicate(self, it);
    }

    fn visit_object_property(&mut self, it: &ObjectProperty<'a>) {
        if it.shorthand {
            self.skipped.insert(it.value.span().start);
        }
        walk::walk_object_property(self, it);
    }

    fn visit_jsx_attribute(&mut self, it: &JSXAttribute<'a>) {
        if let Some(JSXAttributeValue::StringLiteral(value)) = &it.value {
            self.skipped.insert(value.span.start);
        }
        walk::walk_jsx_attribute(self, it);
    }

    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        self.top_level_await(&it.name, it.span);
    }

    fn visit_label_identifier(&mut self, it: &LabelIdentifier<'a>) {
        self.top_level_await(&it.name, it.span);
    }

    fn visit_binary_expression(&mut self, it: &BinaryExpression<'a>) {
        let operator = matches!(
            it.operator,
            BinaryOperator::In | BinaryOperator::Instanceof | BinaryOperator::Exponential
        );
        self.refused |= operator
            && matches!(&it.left, Expression::Identifier(name) if name.name == "await" || name.name == "yield");
        walk::walk_binary_expression(self, it);
    }

    fn visit_for_in_statement(&mut self, it: &ForInStatement<'a>) {
        self.refused |= matches!(
            &it.left,
            ForStatementLeft::VariableDeclaration(declaration)
                if declaration.declarations.iter().any(|declarator| declarator.init.is_some())
        );
        self.refused |= matches!(
            &it.left,
            ForStatementLeft::AssignmentTargetIdentifier(name) if name.name == "let" || name.name == "await"
        );
        walk::walk_for_in_statement(self, it);
    }

    fn visit_for_of_statement(&mut self, it: &ForOfStatement<'a>) {
        self.refused |= !it.r#await
            && matches!(&it.left, ForStatementLeft::AssignmentTargetIdentifier(name) if name.name == "await");
        walk::walk_for_of_statement(self, it);
    }

    fn visit_ts_enum_member(&mut self, it: &TSEnumMember<'a>) {
        self.refused |= matches!(
            it.id,
            TSEnumMemberName::ComputedString(_) | TSEnumMemberName::ComputedTemplateString(_)
        );
        walk::walk_ts_enum_member(self, it);
    }

    fn visit_numeric_literal(&mut self, it: &NumericLiteral<'a>) {
        self.refused |= !self.script && leading_zero(it.span.source_text(self.text));
    }

    fn visit_string_literal(&mut self, it: &StringLiteral<'a>) {
        self.refused |=
            !self.script && !self.skipped.contains(&it.span.start) && octal_escape(it.span.source_text(self.text));
    }
}
