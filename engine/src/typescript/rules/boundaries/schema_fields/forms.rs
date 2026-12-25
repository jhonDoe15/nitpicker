//! `SCHEMA_FORMS`: for each validation library, the calls that build objects, unchecked leaves and containers, and
//! the forms that let unknown keys through.
use regex::Regex;
use std::sync::LazyLock;

pub enum Leaf {
    Call { display: &'static str, no_arguments: bool },
    Value(&'static str),
}

pub enum Rest {
    At(usize),
    Tail,
}

pub struct LooseForm {
    pub factory: Option<&'static str>,
    pub method: Option<&'static str>,
    pub form: &'static str,
    pub rest: Option<Rest>,
    pub unless_false: bool,
    pub option: Option<(usize, &'static str)>,
}

#[derive(PartialEq, Clone, Copy)]
pub enum Element {
    Receiver,
    Arguments,
}

pub struct Forms {
    pub namespaces: &'static [&'static str],
    pub globals: &'static [&'static str],
    pub objects: &'static [&'static str],
    pub leaves: &'static [(&'static str, Leaf)],
    pub casts: &'static [&'static str],
    pub containers: &'static [&'static str],
    pub value_children: &'static [&'static str],
    pub element_methods: &'static [(&'static str, Element)],
    pub loose: &'static [LooseForm],
    pub string_leaves: Option<&'static LazyLock<Regex>>,
    pub example: &'static str,
    pub allowed: &'static str,
}

pub struct SchemaLibrary {
    pub id: &'static str,
    pub packages: &'static [&'static str],
    pub forms: Forms,
}

impl Forms {
    pub fn leaf(&self, name: &str) -> Option<&Leaf> {
        self.leaves
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, leaf)| leaf)
    }

    pub fn element_method(&self, name: &str) -> Option<Element> {
        self.element_methods
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, mode)| *mode)
    }
}

const fn call(display: &'static str) -> Leaf {
    Leaf::Call {
        display,
        no_arguments: false,
    }
}

const fn loose(form: &'static str) -> LooseForm {
    LooseForm {
        factory: None,
        method: None,
        form,
        rest: None,
        unless_false: false,
        option: None,
    }
}

const fn by_factory(factory: &'static str, form: LooseForm) -> LooseForm {
    LooseForm {
        factory: Some(factory),
        ..form
    }
}

const fn by_method(method: &'static str, form: LooseForm) -> LooseForm {
    LooseForm {
        method: Some(method),
        ..form
    }
}

const EMPTY: Forms = Forms {
    namespaces: &[],
    globals: &[],
    objects: &[],
    leaves: &[],
    casts: &[],
    containers: &[],
    value_children: &[],
    element_methods: &[],
    loose: &[],
    string_leaves: None,
    example: "",
    allowed: "undefined",
};

static ARKTYPE_LEAVES: LazyLock<Regex> = LazyLock::new(|| {
    let space = r"[\t\n\x0B\x0C\r\p{Z}\x{FEFF}]";
    Regex::new(&format!(r"^{space}*(unknown|any){space}*(\[\]{space}*)*$")).expect("pattern")
});
const ALLOW_UNKNOWN: &str = "allowUnknown: true";

pub static SCHEMA_LIBRARIES: [SchemaLibrary; 12] = [
    SchemaLibrary {
        id: "zod",
        packages: &["zod"],
        forms: Forms {
            namespaces: &["z"],
            globals: &["z", "zod"],
            objects: &["object", "strictObject", "looseObject"],
            leaves: &[("unknown", call("z.unknown()")), ("any", call("z.any()"))],
            casts: &["custom"],
            containers: &[
                "record", "array", "set", "map", "tuple", "optional", "nullable", "nullish", "readonly",
            ],
            element_methods: &[("array", Element::Receiver)],
            example: "z.string().trim().min(1) or z.email()",
            allowed: "z.object({...}), which drops unknown keys, or z.strictObject({...}) to reject them",
            loose: &[
                by_factory("looseObject", loose("z.looseObject()")),
                by_method("passthrough", loose(".passthrough()")),
                by_method("loose", loose(".loose()")),
                by_method(
                    "catchall",
                    LooseForm {
                        rest: Some(Rest::At(0)),
                        ..loose(".catchall(z.unknown())")
                    },
                ),
            ],
            ..EMPTY
        },
    },
    SchemaLibrary {
        id: "valibot",
        packages: &["valibot"],
        forms: Forms {
            objects: &["object", "strictObject", "looseObject", "objectWithRest"],
            leaves: &[("unknown", call("v.unknown()")), ("any", call("v.any()"))],
            containers: &[
                "array",
                "record",
                "set",
                "map",
                "tuple",
                "optional",
                "nullable",
                "nullish",
                "exactOptional",
                "undefinedable",
                "nonOptional",
                "nonNullable",
                "nonNullish",
            ],
            example: "v.pipe(v.string(), v.trim(), v.minLength(1)) or v.pipe(v.string(), v.email())",
            allowed: "v.object({...}), which drops unknown keys, or v.strictObject({...}) to reject them",
            loose: &[
                by_factory("looseObject", loose("v.looseObject()")),
                by_factory(
                    "objectWithRest",
                    LooseForm {
                        rest: Some(Rest::At(1)),
                        ..loose("v.objectWithRest(..., v.unknown())")
                    },
                ),
            ],
            ..EMPTY
        },
    },
    SchemaLibrary {
        id: "yup",
        packages: &["yup"],
        forms: Forms {
            objects: &["object"],
            leaves: &[(
                "mixed",
                Leaf::Call {
                    display: "yup.mixed()",
                    no_arguments: true,
                },
            )],
            containers: &["array"],
            element_methods: &[("of", Element::Arguments)],
            example: "yup.string().trim().required() or mixed().oneOf([...]) or mixed().test(...)",
            ..EMPTY
        },
    },
    SchemaLibrary {
        id: "joi",
        packages: &["joi", "@hapi/joi"],
        forms: Forms {
            objects: &["object"],
            leaves: &[("any", call("Joi.any()"))],
            containers: &["array"],
            element_methods: &[("items", Element::Arguments)],
            example: "Joi.string().trim().min(1) or Joi.any().valid(...) or Joi.any().custom(...)",
            allowed: "Joi.object({...}) as it is, which rejects unknown keys, or name the extra keys",
            loose: &[
                by_method(
                    "unknown",
                    LooseForm {
                        unless_false: true,
                        ..loose(".unknown()")
                    },
                ),
                by_method(
                    "pattern",
                    LooseForm {
                        rest: Some(Rest::At(1)),
                        ..loose(".pattern(key, Joi.any())")
                    },
                ),
                by_method(
                    "prefs",
                    LooseForm {
                        option: Some((0, "allowUnknown")),
                        ..loose(ALLOW_UNKNOWN)
                    },
                ),
                by_method(
                    "preferences",
                    LooseForm {
                        option: Some((0, "allowUnknown")),
                        ..loose(ALLOW_UNKNOWN)
                    },
                ),
                by_method(
                    "options",
                    LooseForm {
                        option: Some((0, "allowUnknown")),
                        ..loose(ALLOW_UNKNOWN)
                    },
                ),
            ],
            ..EMPTY
        },
    },
    SchemaLibrary {
        id: "io-ts",
        packages: &["io-ts"],
        forms: Forms {
            objects: &["type", "strict", "partial"],
            leaves: &[("unknown", Leaf::Value("t.unknown")), ("any", Leaf::Value("t.any"))],
            containers: &["array", "readonlyArray", "record", "readonly", "tuple"],
            example: "t.string with a refinement or a branded codec",
            ..EMPTY
        },
    },
    SchemaLibrary {
        id: "arktype",
        packages: &["arktype"],
        forms: Forms {
            objects: &["type"],
            string_leaves: Some(&ARKTYPE_LEAVES),
            example: "\"string > 0\" or \"string.email\"",
            ..EMPTY
        },
    },
    SchemaLibrary {
        id: "ajv",
        packages: &["ajv"],
        forms: Forms {
            example: "{ type: 'string', minLength: 1 } or { type: 'string', format: 'email' }",
            allowed: "additionalProperties: false, which rejects unknown keys (removeAdditional on the Ajv instance drops them instead)",
            ..EMPTY
        },
    },
    SchemaLibrary {
        id: "typebox",
        packages: &["@sinclair/typebox", "typebox"],
        forms: Forms {
            namespaces: &["Type"],
            objects: &["Object"],
            leaves: &[("Unknown", call("Type.Unknown()")), ("Any", call("Type.Any()"))],
            containers: &["Array", "Record", "Tuple", "Optional", "Readonly", "ReadonlyOptional"],
            example: "Type.String({ minLength: 1 }) or Type.String({ format: 'email' })",
            allowed: "Type.Object({...}) without additionalProperties, which Value.Parse cleans of unknown keys, or additionalProperties: false to reject them",
            loose: &[by_factory(
                "Object",
                LooseForm {
                    option: Some((1, "additionalProperties")),
                    ..loose("additionalProperties: true or an unchecked schema")
                },
            )],
            ..EMPTY
        },
    },
    SchemaLibrary {
        id: "superstruct",
        packages: &["superstruct"],
        forms: Forms {
            objects: &["object", "type", "partial"],
            leaves: &[("unknown", call("unknown()")), ("any", call("any()"))],
            containers: &[
                "array",
                "record",
                "set",
                "map",
                "tuple",
                "optional",
                "nullable",
                "defaulted",
            ],
            example: "nonempty(string()) or refine(string(), ...)",
            ..EMPTY
        },
    },
    SchemaLibrary {
        id: "runtypes",
        packages: &["runtypes"],
        forms: Forms {
            objects: &["Object", "Record", "Partial"],
            leaves: &[("Unknown", Leaf::Value("Unknown"))],
            containers: &["Array", "Dictionary", "Record", "Tuple", "Optional"],
            example: "String.withConstraint(...) or a literal union",
            ..EMPTY
        },
    },
    SchemaLibrary {
        id: "effect",
        packages: &["effect", "@effect/schema"],
        forms: Forms {
            namespaces: &["Schema"],
            objects: &["Struct"],
            leaves: &[
                ("Unknown", Leaf::Value("Schema.Unknown")),
                ("Any", Leaf::Value("Schema.Any")),
            ],
            containers: &[
                "Array",
                "NonEmptyArray",
                "Record",
                "Tuple",
                "optional",
                "optionalWith",
                "NullOr",
                "UndefinedOr",
                "NullishOr",
                "mutable",
            ],
            value_children: &["Record"],
            example: "Schema.NonEmptyTrimmedString or Schema.String.pipe(Schema.pattern(...))",
            allowed: "Schema.Struct({...}) without the index signature, which drops unknown keys on decode, or a Record whose value schema validates",
            loose: &[by_factory(
                "Struct",
                LooseForm {
                    rest: Some(Rest::Tail),
                    ..loose("A Struct index signature of Schema.Unknown or Schema.Any")
                },
            )],
            ..EMPTY
        },
    },
    SchemaLibrary {
        id: "valita",
        packages: &["@badrap/valita"],
        forms: Forms {
            objects: &["object"],
            leaves: &[("unknown", call("v.unknown()"))],
            containers: &["array", "record", "tuple"],
            example: "v.string().assert((value) => value.length > 0)",
            allowed: "v.object({...}), which rejects unknown keys, or .rest() with a validating schema",
            loose: &[by_method(
                "rest",
                LooseForm {
                    rest: Some(Rest::At(0)),
                    ..loose(".rest(v.unknown())")
                },
            )],
            ..EMPTY
        },
    },
];

const SHAPE_METHODS: [&str; 6] = ["extend", "safeExtend", "augment", "shape", "keys", "append"];
const NON_VALIDATING_METHODS: [&str; 25] = [
    "optional",
    "nullable",
    "nullish",
    "default",
    "prefault",
    "catch",
    "describe",
    "meta",
    "readonly",
    "brand",
    "required",
    "notRequired",
    "defined",
    "nonNullable",
    "label",
    "description",
    "note",
    "tag",
    "example",
    "allow",
    "empty",
    "failover",
    "exist",
    "annotations",
    "withBrand",
];

pub fn is_shape_method(name: Option<&str>) -> bool {
    name.is_some_and(|name| SHAPE_METHODS.contains(&name))
}

pub fn is_non_validating_method(name: Option<&str>) -> bool {
    name.is_some_and(|name| NON_VALIDATING_METHODS.contains(&name))
}

pub fn library(id: &str) -> &'static SchemaLibrary {
    SCHEMA_LIBRARIES
        .iter()
        .find(|library| library.id == id)
        .expect("known library")
}
