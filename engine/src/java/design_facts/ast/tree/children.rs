use super::{Ast, Id, Kind};

impl Ast<'_> {
    /// Calls `visit` on each child of a node, in the order javac's `TreeScanner` visits them.
    pub(in crate::java::design_facts) fn children(&self, id: Id, visit: &mut dyn FnMut(Id)) {
        let mut each = |ids: &[Id]| ids.iter().for_each(|id| visit(*id));
        match self.kind(id) {
            Kind::Class(class) => {
                each(&class.mods.annotations);
                each(&class.bounds);
                each(class.extends.as_slice());
                each(&class.implements);
                each(&class.members);
            }
            Kind::Method(method) => {
                each(&method.mods.annotations);
                each(&method.bounds);
                each(&method.params);
                each(method.body.as_slice());
            }
            Kind::Variable(variable) => {
                each(&variable.mods.annotations);
                each(variable.ty.as_slice());
                each(variable.init.as_slice());
            }
            Kind::Annotation(name, arguments) => {
                each(&[*name]);
                each(arguments);
            }
            Kind::Block(all) | Kind::Other(all) | Kind::NewArray(all) => each(all),
            Kind::Empty | Kind::Break | Kind::DefaultLabel | Kind::Identifier(_) | Kind::Literal(_) => {}
            Kind::Primitive(_) | Kind::Wildcard(None) => {}
            Kind::Statement(one) | Kind::Throw(one) | Kind::Yield(one) | Kind::Parens(one) => each(&[*one]),
            Kind::ConstantLabel(one) | Kind::PatternLabel(one) | Kind::Select(one, _) => each(&[*one]),
            Kind::BindingPattern(one) | Kind::ArrayType(one) | Kind::Annotated(one) => each(&[*one]),
            Kind::Unary { operand, .. } => each(&[*operand]),
            Kind::Wildcard(Some((_, bound))) => each(&[*bound]),
            Kind::MemberReference { qualifier, .. } => each(&[*qualifier]),
            Kind::Return(value) => each(value.as_slice()),
            Kind::If(condition, then, otherwise) => {
                each(&[*condition, *then]);
                each(otherwise.as_slice());
            }
            Kind::Switch(selector, cases) => {
                each(&[*selector]);
                each(cases);
            }
            Kind::Case {
                labels, guard, body, ..
            } => {
                each(labels);
                each(guard.as_slice());
                each(body);
            }
            Kind::For {
                init,
                condition,
                update,
                body,
            } => {
                each(init);
                each(condition.as_slice());
                each(update);
                each(&[*body]);
            }
            Kind::ForEach(a, b, c) | Kind::Conditional(a, b, c) => each(&[*a, *b, *c]),
            Kind::While(a, b) | Kind::DoWhile(a, b) | Kind::Catch(a, b) | Kind::Binary(_, a, b) => each(&[*a, *b]),
            Kind::Assign(a, b) | Kind::Compound(a, b) | Kind::InstanceOf(a, b) => each(&[*a, *b]),
            Kind::Cast(a, b) | Kind::ArrayAccess(a, b) => each(&[*a, *b]),
            Kind::Try {
                resources,
                block,
                catches,
                finally,
            } => {
                each(resources);
                each(&[*block]);
                each(catches);
                each(finally.as_slice());
            }
            Kind::Invoke { select, arguments, .. } => {
                each(&[*select]);
                each(arguments);
            }
            Kind::NewClass {
                enclosing,
                ty,
                arguments,
                body,
            } => {
                each(enclosing.as_slice());
                each(&[*ty]);
                each(arguments);
                each(body.as_slice());
            }
            Kind::Lambda(params, body) => {
                each(params);
                each(&[*body]);
            }
            Kind::Parameterized(base, arguments) => {
                each(&[*base]);
                each(arguments);
            }
            Kind::RecordPattern(ty, nested) => {
                each(&[*ty]);
                each(nested);
            }
        }
    }

    pub(in crate::java::design_facts) fn child_list(&self, id: Id) -> Vec<Id> {
        let mut found = Vec::new();
        self.children(id, &mut |child| found.push(child));
        found
    }
}
