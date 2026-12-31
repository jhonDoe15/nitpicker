use crate::java::formatter::doc::{Blank, Fill, Indent, ZERO};
use crate::java::formatter::syntax::{Child, Constant, Directive, Node, TypeDeclaration, TypeKind};
use crate::java::formatter::visit::Visitor;

impl<'t> Visitor<'_, 't> {
    pub fn class(&mut self, declared: &TypeDeclaration<'t>) {
        self.type_modifiers(&declared.modifiers);
        let is_interface = declared.kind == TypeKind::Interface;
        self.token(if is_interface { "interface" } else { "class" });
        self.builder.space();
        self.token(declared.name);
        if !declared.parameters.is_empty() {
            self.token("<");
        }
        self.builder.open(self.plus(4));
        let has_more = declared.superclass.is_some() || !declared.interfaces.is_empty() || !declared.permits.is_empty();
        self.header_parameters(declared, has_more);
        if let Some(superclass) = &declared.superclass {
            self.builder.fill(" ");
            self.token("extends");
            self.builder.space();
            self.scan(superclass);
        }
        self.header_types(
            if is_interface { "extends" } else { "implements" },
            &declared.interfaces,
        );
        self.header_types("permits", &declared.permits);
        self.builder.close();
        self.body(&declared.members, true, true);
        self.drop_semicolons();
    }

    fn header_parameters(&mut self, declared: &TypeDeclaration<'t>, has_more: bool) {
        if !declared.parameters.is_empty() {
            let indent = if has_more { self.plus(4) } else { ZERO };
            self.type_parameters(&declared.parameters, indent);
        }
    }

    /// The type parameters behind the `<`.
    pub fn type_parameters(&mut self, parameters: &[Node<'t>], indent: Indent) {
        self.builder.open(indent);
        self.builder.unified("");
        self.builder.open(ZERO);
        self.list(parameters, ",", Fill::Unified);
        self.token(">");
        self.builder.close();
        self.builder.close();
    }

    fn header_types(&mut self, word: &str, types: &[Node<'t>]) {
        if types.is_empty() {
            return;
        }
        self.builder.fill(" ");
        self.builder.open(if types.len() > 1 { self.plus(4) } else { ZERO });
        self.token(word);
        self.builder.space();
        self.list(types, ",", Fill::Unified);
        self.builder.close();
    }

    pub fn record(&mut self, declared: &TypeDeclaration<'t>) {
        self.type_modifiers(&declared.modifiers);
        self.token("record");
        self.builder.space();
        self.token(declared.name);
        if !declared.parameters.is_empty() {
            self.token("<");
        }
        self.builder.open(self.plus(4));
        self.header_parameters(declared, !declared.interfaces.is_empty());
        self.token("(");
        if !declared.components.is_empty() {
            self.builder.fill("");
        }
        self.formals(None, &declared.components, true);
        self.token(")");
        self.header_types("implements", &declared.interfaces);
        self.builder.close();
        self.body(&declared.members, true, true);
        self.drop_semicolons();
    }

    pub fn annotation_type(&mut self, declared: &TypeDeclaration<'t>) {
        self.builder.open(ZERO);
        self.type_modifiers(&declared.modifiers);
        self.builder.open(ZERO);
        self.token("@");
        self.token("interface");
        self.builder.unified(" ");
        self.token(declared.name);
        self.builder.close();
        self.builder.close();
        self.body(&declared.members, true, true);
        self.builder.guess(";");
    }

    pub fn enumeration(&mut self, declared: &TypeDeclaration<'t>) {
        self.builder.open(ZERO);
        self.type_modifiers(&declared.modifiers);
        self.builder.open(self.plus(4));
        self.token("enum");
        self.builder.unified(" ");
        self.token(declared.name);
        self.builder.close();
        self.builder.close();
        if !declared.interfaces.is_empty() {
            self.builder.open(self.plus(4));
            self.builder.unified(" ");
            self.builder.open(self.plus(4));
            self.token("implements");
            self.builder.unified(" ");
            self.builder.open(ZERO);
            self.list(&declared.interfaces, ",", Fill::Independent);
            self.builder.close();
            self.builder.close();
            self.builder.close();
        }
        self.builder.space();
        self.opening_brace();
        if declared.constants.is_empty() && declared.members.is_empty() {
            self.empty_enumeration();
        } else {
            self.enumeration_body(declared);
        }
        self.builder.guess(";");
    }

    fn empty_enumeration(&mut self) {
        let has_semicolon = self.builder.peek() == ";";
        if has_semicolon {
            self.builder.open(self.plus(2));
            self.builder.forced();
            self.token(";");
            self.builder.forced();
            self.drop_semicolons();
            self.builder.close();
        }
        self.builder.open(ZERO);
        if has_semicolon {
            self.builder.forced();
        }
        self.builder.blank(Blank::No);
        let indent = if has_semicolon { self.plus(2) } else { ZERO };
        self.builder.token("}", indent, None);
        self.builder.close();
    }

    fn enumeration_body(&mut self, declared: &TypeDeclaration<'t>) {
        self.builder.open(self.plus(2));
        self.builder.blank(Blank::No);
        self.builder.forced();
        self.builder.open(ZERO);
        for (at, constant) in declared.constants.iter().enumerate() {
            if at > 0 {
                self.token(",");
                self.builder.forced();
                self.builder.blank(Blank::Preserve);
            }
            self.constant(constant);
        }
        if self.builder.peek() == "," {
            self.token(",");
            self.builder.forced();
        }
        self.builder.close();
        self.builder.close();
        if self.builder.peek() == ";" {
            self.builder.open(self.plus(2));
            self.token(";");
            self.builder.forced();
            self.drop_semicolons();
            self.builder.close();
        }
        self.builder.open(ZERO);
        self.body(&declared.members, false, false);
        self.builder.forced();
        self.builder.blank(Blank::No);
        self.closing_brace();
        self.builder.close();
    }

    fn constant(&mut self, constant: &Constant<'t>) {
        for annotation in &constant.annotations {
            self.scan(annotation);
            self.builder.forced();
        }
        self.token(constant.name);
        if constant.arguments.is_empty() {
            self.builder.guess("(");
            self.builder.guess(")");
        } else {
            let indent = self.plus(4);
            self.arguments(&constant.arguments, indent);
        }
        if let Some(body) = &constant.body {
            self.body(body, true, true);
        }
    }

    pub fn module(&mut self, annotations: &[Node<'t>], name: &Child<'t>, directives: &[Directive<'t>]) {
        for annotation in annotations {
            self.scan(annotation);
            self.builder.forced();
        }
        if self.builder.peek() == "open" {
            self.token("open");
            self.builder.space();
        }
        self.token("module");
        self.builder.space();
        self.scan(name);
        self.builder.space();
        if directives.is_empty() {
            self.opening_brace();
            self.builder.blank(Blank::No);
            self.closing_brace();
            return;
        }
        self.builder.open(self.plus(2));
        self.token("{");
        self.builder.forced();
        let mut previous = None;
        for directive in directives {
            let is_new = previous.is_some_and(|word| word != directive.word);
            self.builder.blank(if is_new { Blank::Yes } else { Blank::No });
            self.builder.forced();
            self.directive(directive);
            previous = Some(directive.word);
        }
        self.builder.close();
        self.builder.forced();
        self.token("}");
    }

    fn directive(&mut self, directive: &Directive<'t>) {
        self.token(directive.word);
        self.builder.space();
        while matches!(self.builder.peek(), "static" | "transitive") && self.builder.peek_at(1) != ";" {
            self.token(self.builder.peek());
            self.builder.space();
        }
        self.scan(&directive.name);
        if !directive.items.is_empty() {
            self.builder.open(self.plus(4));
            self.builder.space();
            self.token(directive.separator);
            self.builder.forced();
            for (at, item) in directive.items.iter().enumerate() {
                if at > 0 {
                    self.token(",");
                    self.builder.forced();
                }
                self.scan(item);
            }
            self.token(";");
            self.builder.close();
        } else {
            self.token(";");
        }
    }
}
