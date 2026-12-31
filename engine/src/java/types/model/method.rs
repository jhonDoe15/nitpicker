//! A method of a class as the index holds it, and what javac's method symbol gives beyond its signature.
use super::Type;
use std::sync::Arc;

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

impl Method {
    pub fn is_instance_method(&self) -> bool {
        !self.is_static && self.name != "<init>"
    }

    pub fn is_neither_static_nor_private(&self) -> bool {
        !self.is_static && !self.is_private
    }

    pub fn takes_only_receiver(&self) -> bool {
        !self.is_static && self.parameters.is_empty()
    }

    pub fn is_hash_code(&self) -> bool {
        self.name == "hashCode" && self.parameters.is_empty()
    }

    /// `getClass()` gives `Class<? extends |T|>`, which holds a raw type for a generic class.
    pub fn is_get_class(&self) -> bool {
        self.name == "getClass" && self.parameters.is_empty()
    }
}

/// What javac's method symbol gives beyond its signature: modifiers and annotations as written, for checks that compare
/// an override with the method it overrides.
#[derive(Clone, Debug, Default)]
pub struct Detail {
    /// Access bits as in a class file: public, private, protected, static, final, synchronized, native, abstract,
    /// strictfp.
    pub access: u16,
    /// Full names of the annotations on the method, and on each parameter, with `.` before a member class.
    pub annotations: Vec<String>,
    pub parameter_annotations: Vec<Vec<String>>,
    /// The lock expressions the method's `@GuardedBy` annotations name, in order.
    pub guards: Vec<crate::java::types::guards::Expr>,
    /// The parameter types as javac prints them when they carry type annotations from a class file; empty otherwise.
    pub marked: String,
    /// Each parameter position and type path that carries a type-use annotation named `Nullable`, from a class file.
    pub nullable_types: Vec<(u8, Vec<(u8, u8)>)>,
    /// The annotations of `annotation_values::KEPT` on the method, with their element values.
    pub kept: Vec<crate::java::types::annotation_values::Kept>,
    /// The same for each parameter, in order; empty when no parameter was read.
    pub parameter_kept: Vec<Vec<crate::java::types::annotation_values::Kept>>,
    /// Full names of the type annotations a class file writes directly on the result type, all of them, not only the
    /// nullable ones; empty for a source method. `errorprone::null_check_gate` reads them next to `annotations`.
    pub result_marks: Vec<String>,
    /// The positions of the type parameters of the method that carry `@ImmutableTypeParameter`; from a source file,
    /// any annotation of that simple name.
    pub immutable_type_parameters: Vec<u8>,
    /// A type parameter has a bound that names another type variable, which the erased bound no longer tells.
    pub linked_bounds: bool,
    /// From a class file: the type arguments the parameters, result and throws clause write on a class around a member
    /// class, which their types do not keep. Nothing for a method of a source file.
    pub outer_arguments: Option<Vec<Type>>,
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
