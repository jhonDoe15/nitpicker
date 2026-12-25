use std::sync::Arc;

pub const OBJECT: &str = "java.lang.Object";

/// A type as written: class types keep their type arguments, members keep their type variables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Type {
    Primitive(&'static str),
    Class(String, Vec<Type>),
    Array(Box<Type>),
    Variable(String),
    /// An unbounded wildcard argument: stands for the bound of the parameter it fills.
    Wildcard,
    /// A bounded wildcard argument, kept only where types are printed: `true` for `? super`.
    Bounded(bool, Box<Type>),
    Null,
}

impl Type {
    /// Whether `test` holds for the type or for a part of it: a type argument, an array element or a wildcard bound.
    pub fn contains(&self, test: &dyn Fn(&Type) -> bool) -> bool {
        test(self)
            || match self {
                Type::Class(_, arguments) => arguments.iter().any(|argument| argument.contains(test)),
                Type::Array(inner) | Type::Bounded(_, inner) => inner.contains(test),
                _ => false,
            }
    }
    /// Whether a wildcard, bounded or not, stands anywhere in the type.
    pub fn has_wildcard(&self) -> bool {
        self.contains(&|part| matches!(part, Type::Wildcard | Type::Bounded(..)))
    }
    pub fn class(name: &str) -> Type {
        Type::Class(name.to_string(), Vec::new())
    }
    pub fn name(&self) -> String {
        match self {
            Type::Primitive(name) => (*name).to_string(),
            Type::Class(name, _) | Type::Variable(name) => name.clone(),
            Type::Array(element) => format!("{}[]", element.name()),
            Type::Null => "null".to_string(),
            Type::Wildcard => OBJECT.to_string(),
            Type::Bounded(_, bound) => bound.name(),
        }
    }
    /// The same type without type arguments. Variables are expected to be replaced before this.
    pub fn erased(&self) -> Type {
        match self {
            Type::Class(name, _) => Type::class(name.split('&').next().unwrap_or(name)),
            Type::Array(element) => Type::Array(Box::new(element.erased())),
            Type::Variable(_) | Type::Wildcard => Type::class(OBJECT),
            Type::Bounded(_, bound) => bound.erased(),
            other => other.clone(),
        }
    }
    pub fn substitute(&self, map: &Bindings) -> Type {
        match self {
            Type::Variable(name) => map.get(name).cloned().unwrap_or_else(|| self.clone()),
            Type::Class(name, arguments) => Type::Class(
                name.clone(),
                arguments.iter().map(|argument| argument.substitute(map)).collect(),
            ),
            Type::Array(element) => Type::Array(Box::new(element.substitute(map))),
            Type::Bounded(lower, bound) => Type::Bounded(*lower, Box::new(bound.substitute(map))),
            other => other.clone(),
        }
    }
    /// Still a type variable at the top, so nothing is known about the value's class.
    pub fn open(&self) -> bool {
        match self {
            Type::Variable(_) => true,
            Type::Array(element) => element.open(),
            _ => false,
        }
    }
    pub fn mentions_variable(&self) -> bool {
        match self {
            Type::Variable(_) => true,
            Type::Class(_, arguments) => arguments.iter().any(Type::mentions_variable),
            Type::Array(element) | Type::Bounded(_, element) => element.mentions_variable(),
            _ => false,
        }
    }
    /// The primitive a wrapper class stands for; any other type as it is.
    pub fn unboxed_or_same(self) -> Type {
        let primitive = match &self {
            Type::Class(name, _) => match name.as_str() {
                "java.lang.Integer" => "int",
                "java.lang.Long" => "long",
                "java.lang.Short" => "short",
                "java.lang.Byte" => "byte",
                "java.lang.Character" => "char",
                "java.lang.Double" => "double",
                "java.lang.Float" => "float",
                "java.lang.Boolean" => "boolean",
                _ => return self,
            },
            _ => return self,
        };
        Type::Primitive(primitive)
    }
    pub fn boxed(self) -> Type {
        match self {
            Type::Primitive(name) => Type::class(match name {
                "int" => "java.lang.Integer",
                "long" => "java.lang.Long",
                "short" => "java.lang.Short",
                "byte" => "java.lang.Byte",
                "char" => "java.lang.Character",
                "double" => "java.lang.Double",
                "float" => "java.lang.Float",
                "boolean" => "java.lang.Boolean",
                _ => "java.lang.Void",
            }),
            other => other,
        }
    }
}

/// What type variables stand for, by name.
pub type Bindings = rustc_hash::FxHashMap<String, Type>;

/// Facts about a class, method or field beyond what type resolution needs, as bits of `flags`.
pub mod flag {
    pub const FINAL: u32 = 1;
    pub const PUBLIC: u32 = 2;
    pub const PROTECTED: u32 = 4;
    pub const STATIC: u32 = 8;
    pub const ABSTRACT: u32 = 16;
    pub const ENUM: u32 = 32;
    pub const RECORD: u32 = 64;
    pub const SEALED: u32 = 128;
    /// Carries `@java.lang.Deprecated`.
    pub const DEPRECATED: u32 = 256;
    pub const ANNOTATION: u32 = 512;
    /// A member class only its outer class sees.
    pub const PRIVATE: u32 = 1024;
    /// Carries an annotation named `CheckReturnValue` or `MustUseReturnValues`; set for packages too.
    pub const CHECK_RESULT: u32 = 2048;
    /// Carries an annotation named `CanIgnoreReturnValue` or `IgnorableReturnValue`.
    pub const IGNORE_RESULT: u32 = 4096;
    /// A class with `@AutoValue`.
    pub const AUTO_VALUE: u32 = 8192;
    /// A class with `@AutoValue.Builder` or `@AutoBuilder`.
    pub const AUTO_BUILDER: u32 = 16384;
    /// A class with one of Dagger's component builder annotations.
    pub const DAGGER_BUILDER: u32 = 32768;
    /// Carries Error Prone's own `@CanIgnoreReturnValue`.
    pub const MAY_IGNORE: u32 = 1 << 16;
    /// Carries an annotation named `Keep` or `UsedReflectively`.
    pub const KEPT: u32 = 1 << 17;
    /// Carries Error Prone's `@Immutable`.
    pub const IMMUTABLE: u32 = 1 << 18;
    /// A field or a method's result carries an annotation named `Nullable` or `CheckForNull`.
    pub const NULLABLE: u32 = 1 << 19;
    /// The class comes from a source file of the run, not from the class path.
    pub const SOURCE: u32 = 1 << 20;
    /// A field or a method's result carries `@CheckForNull`, or an annotation that is a nickname for it. On an
    /// annotation class: the class itself carries `@CheckForNull`, which makes it such a nickname.
    pub const CHECK_FOR_NULL: u32 = 1 << 21;
    /// A member read from a class file carries an annotation that may be such a nickname: one of the
    /// class's `null_nicknames`.
    pub const MAYBE_CHECK_FOR_NULL: u32 = 1 << 22;
    /// A `volatile` field.
    pub const VOLATILE: u32 = 1 << 23;
    /// A class or a package carries an annotation named `NullMarked`: NullAway checks its code.
    pub const NULL_MARKED: u32 = 1 << 24;
    /// A class or a package carries an annotation named `NullUnmarked`.
    pub const NULL_UNMARKED: u32 = 1 << 25;
    /// A variable arity method whose array itself may be null (`Object @Nullable ...`).
    pub const NULLABLE_VARARGS: u32 = 1 << 26;
    /// An annotation type that is itself a scope annotation (`@Scope`, `@ScopeAnnotation`).
    pub const SCOPE_ANNOTATION: u32 = 1 << 27;
    /// An annotation type that is itself a qualifier (`@Qualifier`, `@BindingAnnotation`).
    pub const QUALIFIER_ANNOTATION: u32 = 1 << 28;
    /// An annotation type with `@Retention(RUNTIME)`.
    pub const RUNTIME_RETENTION: u32 = 1 << 29;
    /// An annotation type with `@Retention(SOURCE)`.
    pub const SOURCE_RETENTION: u32 = 1 << 30;
    /// A field or parameter with `@CompileTimeConstant`.
    pub const COMPILE_TIME_CONSTANT: u32 = 1 << 31;

    pub const IMMUTABLE_NAME: &str = "com.google.errorprone.annotations.Immutable";
    pub const IMMUTABLE_PARAMETER_NAME: &str = "com.google.errorprone.annotations.ImmutableTypeParameter";

    /// The bits `@Retention` gives for the constant it names.
    pub fn of_retention(constant: &str) -> u32 {
        match constant {
            "RUNTIME" => RUNTIME_RETENTION,
            "SOURCE" => SOURCE_RETENTION,
            _ => 0,
        }
    }

    /// The bits an annotation gives, by its full name with `.` between a class and its member class.
    pub fn of_annotation(name: &str) -> u32 {
        match name {
            "com.google.auto.value.AutoValue" => return AUTO_VALUE,
            "com.google.auto.value.AutoValue.Builder" | "com.google.auto.value.AutoBuilder" => return AUTO_BUILDER,
            "javax.inject.Scope" | "jakarta.inject.Scope" | "com.google.inject.ScopeAnnotation" => {
                return SCOPE_ANNOTATION;
            }
            "javax.inject.Qualifier" | "jakarta.inject.Qualifier" | "com.google.inject.BindingAnnotation" => {
                return QUALIFIER_ANNOTATION;
            }
            "dagger.Component.Builder"
            | "dagger.Subcomponent.Builder"
            | "dagger.producers.ProductionComponent.Builder"
            | "dagger.producers.ProductionSubcomponent.Builder" => return DAGGER_BUILDER,
            _ => {}
        }
        let exact = match name {
            "com.google.errorprone.annotations.CanIgnoreReturnValue" => MAY_IGNORE,
            IMMUTABLE_NAME => IMMUTABLE,
            "com.google.errorprone.annotations.CompileTimeConstant" => COMPILE_TIME_CONSTANT,
            _ => 0,
        };
        exact
            | match name.rsplit('.').next().unwrap_or(name) {
                "CheckReturnValue" | "MustUseReturnValues" => CHECK_RESULT,
                "CanIgnoreReturnValue" | "IgnorableReturnValue" => IGNORE_RESULT,
                "Keep" | "UsedReflectively" => KEPT,
                "NullMarked" => NULL_MARKED,
                "NullUnmarked" => NULL_UNMARKED,
                _ => 0,
            }
    }
}

#[derive(Clone, Debug)]
pub struct Field {
    pub name: String,
    /// Erased type, as in the class file descriptor.
    pub kind: Type,
    pub generic: Type,
    pub constant: Option<String>,
    /// The value of a final `int` field set from a literal or read from the class file; for a `float` or `double`
    /// constant from a class file, its IEEE bits.
    pub number: Option<i64>,
    /// Set for a final field whose initializer is a constant expression as long as each listed field
    /// (owner class, name; an empty owner means the classes around the field) is a constant too.
    pub fixed: Option<Vec<(String, String)>>,
    /// The field is a constant for the compiler too: a primitive or a string, and no array.
    pub strict: bool,
    /// Not seen from subclasses.
    pub is_private: bool,
    /// Annotated with `@org.mockito.Mock` and no explicit `answer`.
    pub mock: bool,
    /// Full names of the annotations on the field.
    pub annotations: Vec<String>,
    /// The lock expressions the field's `@GuardedBy` annotations name, in order.
    pub guards: Vec<super::guards::Expr>,
    /// The value of a final field of a source file whose initializer is made of literals, `+` and names.
    pub folded: Option<super::guards::Expr>,
    /// A `static final` field of a source file whose initializer is the literal `null`: null wherever it is read.
    pub null_constant: bool,
    /// Full names of the type annotations a class file writes directly on the field's type, all of them, not only
    /// the nullable ones; empty for a source field. `errorprone::null_check_gate` reads them next to `annotations`.
    pub type_marks: Vec<String>,
    pub flags: u32,
}

/// A method of a class. A clone shares its parts, so that a resolved call costs no copy of the method it names; a
/// change makes a copy of its own.
#[derive(Clone, Debug)]
pub struct Method(Arc<MethodParts>);

impl From<MethodParts> for Method {
    fn from(parts: MethodParts) -> Method {
        Method(Arc::new(parts))
    }
}

impl Method {
    /// The parts, copied when another method shares them.
    pub fn into_parts(self) -> MethodParts {
        Arc::unwrap_or_clone(self.0)
    }
}

impl std::ops::Deref for Method {
    type Target = MethodParts;

    fn deref(&self) -> &MethodParts {
        &self.0
    }
}

impl std::ops::DerefMut for Method {
    fn deref_mut(&mut self) -> &mut MethodParts {
        Arc::make_mut(&mut self.0)
    }
}

#[derive(Clone, Debug)]
pub struct MethodParts {
    pub name: String,
    /// Erased parameter and return types, as in the class file descriptor.
    pub parameters: Vec<Type>,
    pub returns: Type,
    pub generic_parameters: Vec<Type>,
    pub generic_returns: Type,
    pub type_parameters: Vec<String>,
    /// Erased bound of each type parameter, in the same order.
    pub type_bounds: Vec<Type>,
    /// Visible only inside its own package.
    pub package_private: bool,
    pub is_abstract: bool,
    pub is_static: bool,
    /// Not inherited.
    pub is_private: bool,
    pub varargs: bool,
    pub flags: u32,
    /// What the `throws` clause lists, type variables kept.
    pub throws: Vec<Type>,
    /// Parameter names, when the source or the class file gives them; empty otherwise.
    pub names: Vec<String>,
    pub detail: Detail,
    /// The parameter types as javac prints them in a method's name: qualified, with type arguments, comma separated.
    pub shown: String,
    /// Bit per parameter position that is marked nullable.
    pub nullable_parameters: u64,
    /// The text of a `@Contract` annotation on the method; empty without one.
    pub contract: String,
    /// Marked as run right after construction: an annotation named `Initializer` or one of `STARTERS`.
    pub starts: bool,
}

/// What javac's method symbol gives beyond its signature: modifiers and annotations as written, for checks that compare
/// an override with the method it overrides.
#[derive(Clone, Debug, Default)]
pub struct Detail {
    /// Access bits as in a class file: public, private, protected, static, final, synchronized, native, abstract, strictfp.
    pub access: u16,
    /// Full names of the annotations on the method, and on each parameter, with `.` before a member class.
    pub annotations: Vec<String>,
    pub parameter_annotations: Vec<Vec<String>>,
    /// The lock expressions the method's `@GuardedBy` annotations name, in order.
    pub guards: Vec<super::guards::Expr>,
    /// The parameter types as javac prints them when they carry type annotations from a class file; empty otherwise.
    pub marked: String,
    /// Each parameter position and type path that carries a type-use annotation named `Nullable`, from a class file.
    pub nullable_types: Vec<(u8, Vec<(u8, u8)>)>,
    /// The annotations of `annotation_values::KEPT` on the method, with their element values.
    pub kept: Vec<super::annotation_values::Kept>,
    /// The same for each parameter, in order; empty when no parameter was read.
    pub parameter_kept: Vec<Vec<super::annotation_values::Kept>>,
    /// Full names of the type annotations a class file writes directly on the result type, all of them, not only the
    /// nullable ones; empty for a source method. `errorprone::null_check_gate` reads them next to `annotations`.
    pub result_marks: Vec<String>,
    /// The positions of the type parameters of the method that carry `@ImmutableTypeParameter`; from a source file,
    /// any annotation of that simple name.
    pub immutable_type_parameters: Vec<u8>,
    /// From a class file: a nullness type annotation on a type parameter of the method, a bound of one, the result
    /// or a parameter type. javac reads those only from JDK 22 on.
    pub nullness_marks: bool,
    /// A type annotation in a parameter type: any from a class file, one inside the written type from a source file.
    pub parameter_marks: bool,
    /// Lombok wrote the method: re-derived from its annotations (`types/lombok.rs`) or read from a class file as
    /// `@lombok.Generated` (`types/compiled_members.rs`), where the class file replaces what was re-derived.
    pub generated: bool,
    /// From a class file: the code has no instruction that returns and one that throws, so a call always throws.
    /// SpotBugs ends a path at such a call; `spotbugs/halts.rs` reads it.
    pub halts: bool,
}

/// Stands in `Detail::annotations` for JSR-305 `@Nonnull(when = MAYBE | UNKNOWN | NEVER)` read from a source file.
pub const NONNULL_MAYBE: &str = "javax.annotation.Nonnull#maybe";

/// Stands in the annotations of a class, method or field for `@Deprecated(forRemoval = true)`.
pub const DEPRECATED_FOR_REMOVAL: &str = "java.lang.Deprecated#forRemoval";
/// Stands in the annotations of a class, method or field that javac takes as deprecated without `@Deprecated`: a
/// `@deprecated` Javadoc tag in source, or a `Deprecated` attribute in a class file.
pub const DEPRECATED_BY_TAG: &str = "java.lang.Deprecated#tag";

/// Stand in `ClassInfo::class_annotations` of an annotation type for a JSR-305 `@TypeQualifierDefault` that lists
/// `PARAMETER` or `METHOD`: the annotation then marks the parameters or the results of what it is put on.
pub const DEFAULT_PARAMETERS: &str = "javax.annotation.meta.TypeQualifierDefault#PARAMETER";
pub const DEFAULT_RESULTS: &str = "javax.annotation.meta.TypeQualifierDefault#METHOD";

/// Where an annotation type may be used, as bits of `ClassInfo::targets`, from its `@Target`.
pub mod target {
    pub const NAMES: &[&str] = &[
        "TYPE",
        "FIELD",
        "METHOD",
        "PARAMETER",
        "CONSTRUCTOR",
        "LOCAL_VARIABLE",
        "ANNOTATION_TYPE",
        "PACKAGE",
        "TYPE_PARAMETER",
        "TYPE_USE",
        "MODULE",
        "RECORD_COMPONENT",
    ];
    pub fn bit(name: &str) -> u16 {
        NAMES.iter().position(|known| *known == name).map_or(0, |at| 1 << at)
    }
}

/// Annotations that make a method an initializer for NullAway: its defaults and the project's own list.
pub const STARTERS: &[&str] = &[
    "jakarta.annotation.PostConstruct",
    "javax.annotation.PostConstruct",
    "org.junit.Before",
    "org.junit.BeforeClass",
    "org.junit.jupiter.api.BeforeAll",
    "org.junit.jupiter.api.BeforeEach",
    "org.springframework.beans.factory.annotation.Autowired",
];

#[derive(Clone, Debug, Default)]
pub struct ClassInfo {
    pub name: String,
    pub package: String,
    pub superclass: Option<String>,
    pub interfaces: Vec<String>,
    pub generic_supers: Vec<Type>,
    /// `generic_supers` with bounded wildcards in their type arguments kept, when any has one; empty otherwise.
    pub bounded_supers: Vec<Type>,
    /// Name and erased bound of each type parameter.
    pub type_parameters: Vec<(String, Type)>,
    /// The first bound of each type parameter with its type arguments, when a class file gives it.
    pub written_bounds: Vec<Type>,
    pub fields: Vec<Field>,
    pub methods: Vec<Method>,
    pub is_interface: bool,
    /// For an enum: how many constants it declares.
    pub enum_constants: Option<u32>,
    /// For a sealed class or interface: the classes it permits.
    pub permitted: Option<Vec<String>>,
    /// For a record: the generic type of each component, in order.
    pub record_components: Option<Vec<Type>>,
    /// For an annotation type with `@Target`: the bits of `target` it lists.
    pub targets: Option<u16>,
    pub flags: u32,
    /// The type parameters that `containerOf` of the class's `@Immutable` names.
    pub container_of: Vec<String>,
    /// The type parameters marked `@ImmutableTypeParameter`.
    pub immutable_parameters: Vec<String>,
    /// Declares an instance method, of any visibility, whose name starts like a setter and that does not
    /// return the class itself.
    pub setter_like: bool,
    /// For a class read from a class file: the annotation classes on its members that may be nicknames for
    /// `@CheckForNull`.
    pub null_nicknames: Vec<String>,
    /// For an annotation type read from source: the modifiers its `@IncompatibleModifiers` lists, as constant names.
    pub incompatible: Vec<String>,
    /// For an annotation type: the modifiers its `@RequiredModifiers` lists, as constant names, those of `value` first.
    pub required: Vec<String>,
    /// Full names of the annotations on the class itself, with `.` before a member class.
    pub class_annotations: Vec<String>,
    /// The reason a `@DoNotMock` on the class gives: its value, or the annotation's default.
    pub do_not_mock: Option<String>,
    /// From a class file: a nullness type annotation on a type parameter of the class or a bound of one.
    pub nullness_bounds: bool,
    /// For a class read from a class file: whether it has an enclosing instance.
    pub outer_instance: Option<bool>,
    /// For a class read from a class file: its private members, which a `@GuardedBy` string may still name.
    pub hidden: Vec<Hidden>,
    /// The declared types of the fields and the results of the methods that hold a bounded wildcard, with it kept.
    pub bounded_members: Vec<BoundedMember>,
}

/// A field (no parameters) or method (its erased parameters) whose declared type holds a bounded wildcard, kept.
#[derive(Clone, Debug)]
pub struct BoundedMember {
    pub name: String,
    pub parameters: Option<Vec<Type>>,
    pub kind: Type,
    /// For a method whose parameter types hold a bounded wildcard: those types with it kept; empty otherwise.
    pub formals: Vec<Type>,
}

impl ClassInfo {
    /// The direct supertypes, with bounded wildcards in their type arguments when asked for.
    pub fn supers(&self, bounded: bool) -> &[Type] {
        if bounded && !self.bounded_supers.is_empty() {
            &self.bounded_supers
        } else {
            &self.generic_supers
        }
    }

    /// The declared type of a field, or the result of a method, with its bounded wildcards kept.
    pub fn bounded_member(&self, name: &str, parameters: Option<&[Type]>) -> Option<&Type> {
        self.bounded_members
            .iter()
            .find(|member| member.name == name && member.parameters.as_deref() == parameters)
            .map(|member| &member.kind)
    }

    /// The generic parameter types of a method with their bounded wildcards kept, when one of them holds one.
    pub fn bounded_formals(&self, name: &str, parameters: &[Type]) -> Option<&[Type]> {
        let member = self
            .bounded_members
            .iter()
            .find(|member| member.name == name && member.parameters.as_deref() == Some(parameters))?;
        (!member.formals.is_empty()).then_some(member.formals.as_slice())
    }
}

/// A private field or method of a class file.
#[derive(Clone, Debug)]
pub struct Hidden {
    pub name: String,
    /// The type descriptor of a field, the method descriptor of a method.
    pub descriptor: String,
    pub is_static: bool,
    pub is_method: bool,
    /// For a method: how many methods that are not private were declared before it.
    pub before: usize,
}

const SETTER_STARTS: &[&str] = &[
    "set", "put", "add", "insert", "delete", "remove", "erase", "clear", "push", "pop", "enqueue", "dequeue", "write",
    "append", "replace",
];

pub fn setter_name(name: &str) -> bool {
    SETTER_STARTS.iter().any(|start| name.starts_with(start))
}

/// Whether a type variable of that name occurs in the type.
pub fn mentions(kind: &Type, variable: &str) -> bool {
    match kind {
        Type::Variable(name) => name == variable,
        Type::Class(_, arguments) => arguments.iter().any(|argument| mentions(argument, variable)),
        Type::Array(element) | Type::Bounded(_, element) => mentions(element, variable),
        _ => false,
    }
}
