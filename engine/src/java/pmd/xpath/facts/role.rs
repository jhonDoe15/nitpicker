//! The code-role facts (`context/role.rs`) asked of the PMD tree: what the container fills, and which classes exist
//! to support tests rather than to be run as one.
use super::super::eval::Machine;
use crate::java::context::{lifecycle, role};
use crate::java::effects::kinds::table;
use crate::java::pmd::tree::ROOT;
use crate::java::types::identity::{compares_identity, fully_known};
use crate::java::types::model::flag;

const BUILDS: &[&str] = &["builder", "newBuilder", "mutate"];

fn carries(annotations: &[Vec<String>], wanted: &[&str]) -> bool {
    annotations
        .iter()
        .any(|carried| carried.iter().any(|name| wanted.contains(&name.as_str())))
}

impl<'a, 't> Machine<'a, 't> {
    /// `nitpicker:injected()`: the container fills the field or parameter. A field carries `@Autowired`, `@Value`,
    /// `@Inject`, `@Resource` or an annotation that carries one of them. A parameter carries `@Value`, `@Qualifier`,
    /// `@Autowired` or `@Named`, or belongs to a `@Bean`, `@Autowired` or `@Inject` method or constructor, or to the
    /// constructor of a stereotype class (`@Component`, `@Service`, `@Configuration`, ...) that declares no other.
    pub fn injected(&self, node: u32) -> bool {
        if let Some((declaration, _)) = self.field_of(node) {
            return carries(&self.annotations_on(declaration), lifecycle::INJECTED_FIELD_ANNOTATIONS);
        }
        let parameter = match self.name(node) {
            "FormalParameter" => node,
            "VariableId" if self.name(self.parent(node)) == "FormalParameter" => self.parent(node),
            _ => return false,
        };
        if carries(&self.annotations_on(parameter), role::INJECTED_PARAMETERS) {
            return true;
        }
        let list = self.parent(parameter);
        let declaration = if list == ROOT { ROOT } else { self.parent(list) };
        if declaration == ROOT || self.name(list) != "FormalParameters" {
            return false;
        }
        match self.name(declaration) {
            "MethodDeclaration" => carries(&self.annotations_on(declaration), role::INJECTING_METHODS),
            "ConstructorDeclaration" => {
                let annotations = self.annotations_on(declaration);
                carries(&annotations, role::INJECTING_METHODS) || self.sole_bean_constructor(declaration)
            }
            _ => false,
        }
    }

    fn sole_bean_constructor(&self, constructor: u32) -> bool {
        let body = self.parent(constructor);
        let Some(owner) = self.owner_of(body) else { return false };
        let constructors = self.kids_named(body, "ConstructorDeclaration").len();
        constructors == 1 && carries(&self.annotations_on(owner), role::STEREOTYPES)
    }

    pub fn reflected_in_tests(&self, node: u32) -> bool {
        self.field_of(node)
            .is_some_and(|(_, name)| self.resolver.index.reflective_writes.contains(&*name))
    }

    /// `nitpicker:supportClass()`: the class exists to be extended or to configure a container, so a test runner
    /// does not run it as a test class of its own: it is abstract, carries `@Configuration`, `@TestConfiguration`,
    /// `@SpringBootConfiguration` or `@AutoConfiguration` (or an annotation that carries one), or a class of the run's
    /// sources extends it.
    pub fn support_class(&self, node: u32) -> bool {
        if self.name(node) != "ClassDeclaration" {
            return false;
        }
        if self.flag_of(node, "Abstract") || carries(&self.annotations_on(node), role::CONFIGURATIONS) {
            return true;
        }
        self.class_name(self.node_type(node))
            .is_some_and(|name| self.resolver.index.extended_in_sources(&name))
    }

    /// `nitpicker:comparesIdentity()`: the expression's class has no `equals` of its own, so `==` and `equals` agree.
    pub fn compares_identity(&self, node: u32) -> bool {
        self.class_name(self.node_type(node)).is_some_and(|name| {
            let index = self.resolver.index;
            fully_known(index, &name) && compares_identity(index, &name)
        })
    }

    /// `nitpicker:callKind()`: what the effects kind table says about a call of a JDK or class path type:
    /// `database`, `remote` or `message` when the call is I/O, `none` when the table covers the type, finds no I/O
    /// and the call only makes something (a static call on the type, or `builder`, `newBuilder`, `mutate`), and the
    /// empty string when nothing is known. The table lists I/O methods, not every other method of a type, so no other
    /// call is called `none`.
    pub fn call_kind(&self, node: u32) -> &'static str {
        if self.name(node) != "MethodCall" {
            return "";
        }
        let Some(receiver) = self.tree.nodes[node as usize].children.first().copied() else {
            return "";
        };
        let Some(owner) = self.class_name(self.node_type(receiver)) else {
            return "";
        };
        if self
            .resolver
            .index
            .get(&owner)
            .is_some_and(|info| info.flags & flag::SOURCE != 0)
        {
            return "";
        }
        let Some(method) = self.text_of(node, "MethodName") else {
            return "";
        };
        match table::call_kind(&method, |row| {
            self.node_type_is(receiver, &row.replace('/', "."), false)
        }) {
            "none" if self.name(receiver) != "TypeExpression" && !BUILDS.contains(&&*method) => "",
            kind => kind,
        }
    }
}
