//! Which properties the ported rules read as PMD reads them, so that a ruleset may set them.
use super::ctx::Ctx;
use super::naming::{any_in, whole};

#[derive(Clone, Copy)]
enum Reads {
    /// A number above zero.
    Limit,
    Flag,
    /// Names with commas between them.
    Names,
    /// A pattern that must match all of a text.
    Whole,
    /// A pattern that may match any part of a text.
    Part,
    Requirement,
    /// Some of these names, with commas between them.
    Options(&'static [&'static str]),
}
use Reads::{Flag, Limit, Names, Options, Part, Requirement, Whole};

const REQUIREMENTS: &[&str] = &["Required", "Ignored", "Unwanted"];

/// What PMD fills in when it prints a pattern in a message.
const VARIABLE: &str = "${";

type Properties = &'static [(&'static str, Reads)];

const RULES: &[(&str, Properties)] = &[
    ("AtLeastOneConstructorRule", &[("ignoredAnnotations", Names)]),
    ("AvoidInstantiatingObjectsInLoopsRule", &[]),
    ("AvoidThrowingNullPointerExceptionRule", &[]),
    (
        "ClassNamingConventionsRule",
        &[
            ("classPattern", Whole),
            ("abstractClassPattern", Whole),
            ("interfacePattern", Whole),
            ("enumPattern", Whole),
            ("annotationPattern", Whole),
            ("utilityClassPattern", Whole),
            ("testClassPattern", Whole),
        ],
    ),
    ("CommentContentRule", &[("forbiddenRegex", Part)]),
    (
        "CommentDefaultAccessModifierRule",
        &[
            ("regex", Whole),
            ("checkTopLevelTypes", Flag),
            ("ignoredAnnotations", Names),
        ],
    ),
    (
        "CommentRequiredRule",
        &[
            ("accessorCommentRequirement", Requirement),
            ("methodWithOverrideCommentRequirement", Requirement),
            ("classCommentRequirement", Requirement),
            ("fieldCommentRequirement", Requirement),
            ("publicMethodCommentRequirement", Requirement),
            ("protectedMethodCommentRequirement", Requirement),
            ("enumCommentRequirement", Requirement),
            ("serialVersionUIDCommentRequired", Requirement),
            ("serialPersistentFieldsCommentRequired", Requirement),
        ],
    ),
    ("CommentSizeRule", &[("maxLines", Limit), ("maxLineLength", Limit)]),
    ("ExceptionAsFlowControlRule", &[]),
    (
        "FieldDeclarationsShouldBeAtStartOfClassRule",
        &[
            ("ignoreAnonymousClassDeclarations", Flag),
            ("ignoreEnumDeclarations", Flag),
            ("ignoreInterfaceDeclarations", Flag),
        ],
    ),
    (
        "FieldNamingConventionsRule",
        &[
            ("publicConstantPattern", Whole),
            ("constantPattern", Whole),
            ("enumConstantPattern", Whole),
            ("finalFieldPattern", Whole),
            ("staticFieldPattern", Whole),
            ("defaultFieldPattern", Whole),
            ("exclusions", Names),
        ],
    ),
    (
        "FormalParameterNamingConventionsRule",
        &[
            ("methodParameterPattern", Whole),
            ("finalMethodParameterPattern", Whole),
            ("lambdaParameterPattern", Whole),
            ("explicitLambdaParameterPattern", Whole),
        ],
    ),
    ("ImmutableFieldRule", &[]),
    ("ImplicitFunctionalInterfaceRule", &[]),
    ("InsufficientStringBufferDeclarationRule", &[]),
    (
        "InvalidJavaBeanRule",
        &[("ensureSerialization", Flag), ("packages", Names)],
    ),
    ("LawOfDemeterRule", &[("trustRadius", Limit)]),
    (
        "LinguisticNamingRule",
        &[
            ("ignoredAnnotations", Names),
            ("checkBooleanMethod", Flag),
            ("checkGetters", Flag),
            ("checkSetters", Flag),
            ("checkPrefixedTransformMethods", Flag),
            ("checkTransformMethods", Flag),
            ("checkFields", Flag),
            ("checkVariables", Flag),
            ("booleanMethodPrefixes", Names),
            ("transformMethodNames", Names),
            ("booleanFieldPrefixes", Names),
        ],
    ),
    ("LocalVariableCouldBeFinalRule", &[("ignoreForEachDecl", Flag)]),
    (
        "LocalVariableNamingConventionsRule",
        &[
            ("localVarPattern", Whole),
            ("finalVarPattern", Whole),
            ("catchParameterPattern", Whole),
        ],
    ),
    ("LoosePackageCouplingRule", &[("packages", Names), ("classes", Names)]),
    ("MethodArgumentCouldBeFinalRule", &[]),
    (
        "MethodNamingConventionsRule",
        &[
            ("methodPattern", Whole),
            ("staticPattern", Whole),
            ("nativePattern", Whole),
            ("junit3TestPattern", Whole),
            ("junit4TestPattern", Whole),
            ("junit5TestPattern", Whole),
        ],
    ),
    ("OnlyOneReturnRule", &[]),
    ("PrematureDeclarationRule", &[]),
    (
        "SignatureDeclareThrowsExceptionRule",
        &[("IgnoreJUnitCompletely", Flag)],
    ),
    ("UnitTestAssertionsShouldIncludeMessageRule", &[]),
    (
        "UnitTestContainsTooManyAssertsRule",
        &[("maximumAsserts", Limit), ("extraAssertMethodNames", Names)],
    ),
    ("UnnecessaryBoxingRule", &[]),
    ("UnnecessaryCastRule", &[]),
    ("UseDiamondOperatorRule", &[]),
    ("AvoidDeeplyNestedIfStmtsRule", &[("problemDepth", Limit)]),
    ("CognitiveComplexityRule", &[("reportLevel", Limit)]),
    ("CouplingBetweenObjectsRule", &[("threshold", Limit)]),
    (
        "CyclomaticComplexityRule",
        &[
            ("methodReportLevel", Limit),
            ("classReportLevel", Limit),
            ("cycloOptions", Options(&["ignoreBooleanPaths", "considerAssert"])),
        ],
    ),
    ("DataClassRule", &[]),
    ("ExcessiveImportsRule", &[("minimum", Limit)]),
    ("ExcessiveParameterListRule", &[("minimum", Limit)]),
    ("ExcessivePublicCountRule", &[("minimum", Limit)]),
    ("GodClassRule", &[]),
    ("NPathComplexityRule", &[("reportLevel", Limit)]),
    (
        "NcssCountRule",
        &[
            ("methodReportLevel", Limit),
            ("classReportLevel", Limit),
            ("ncssOptions", Options(&["countImports"])),
        ],
    ),
    ("SwitchDensityRule", &[("minimum", Limit)]),
];

/// Why a rule of the list above cannot run on the engine with these properties: one it does not have, or a value the
/// engine would read differently.
pub fn problem(class: &str, properties: &mut dyn Iterator<Item = (&str, &str)>) -> Option<String> {
    let (_, known) = RULES.iter().find(|(rule, _)| *rule == class)?;
    let is_read = |name: &str, value: &str| {
        let property = known.iter().find(|(property, _)| *property == name);
        property.is_some_and(|(_, reads)| reads.can_read(value))
    };
    let mut refused = properties.filter(|(name, value)| !is_read(name, value));
    let (name, value) = refused.next()?;
    Some(format!("property {name} has a value the engine does not read: {value}"))
}

/// The names in a list with commas, without the empty ones.
pub fn options_in(value: &str) -> impl Iterator<Item = &str> {
    value.split(',').map(trimmed).filter(|option| !option.is_empty())
}

/// Java's `String.trim`, which leaves spaces outside ASCII.
pub fn trimmed(value: &str) -> &str {
    value.trim_matches(|sign| sign <= ' ')
}

/// The number above zero that a ruleset sets, or the default of the rule.
pub fn limit(ctx: &Ctx, (name, default): (&str, i64)) -> i64 {
    let written = ctx.property(name).and_then(|value| trimmed(value).parse().ok());
    written.unwrap_or(default)
}

impl Reads {
    fn can_read(self, value: &str) -> bool {
        match self {
            Limit => trimmed(value).parse::<i32>().is_ok_and(|limit| limit > 0),
            Flag => matches!(trimmed(value), "true" | "false"),
            Names => {
                value.is_empty() || !value.contains('\\') && value.split(',').all(|name| !trimmed(name).is_empty())
            }
            Whole => !value.contains(VARIABLE) && whole(value).is_some(),
            Part => !value.contains(VARIABLE) && any_in(value).is_some(),
            Requirement => REQUIREMENTS.contains(&value),
            Options(known) => !trimmed(value).is_empty() && options_in(value).all(|option| known.contains(&option)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RULES;
    use std::collections::BTreeSet;

    #[test]
    fn every_property_is_set_in_a_rule_list_that_was_compared_with_pmd() {
        let mut set = BTreeSet::new();
        for list in [
            "tuned/set",
            "tuned/off",
            "usage/set",
            "conversions/set",
            "metrics/limits",
            "metrics/options",
        ] {
            let path = format!("{}/tests/rules/{list}.json", env!("CARGO_MANIFEST_DIR"));
            let written = std::fs::read_to_string(path).expect("rules");
            let rules: Vec<serde_json::Value> = serde_json::from_str(&written).expect("json");
            for rule in &rules {
                let class = rule["port"]
                    .as_str()
                    .and_then(|port| port.rsplit('.').next())
                    .expect("port");
                let properties = rule["properties"].as_object().expect("properties").keys();
                set.extend(properties.map(|property| format!("{class} {property}")));
            }
        }
        for (class, properties) in RULES {
            for (property, _) in *properties {
                assert!(set.contains(&format!("{class} {property}")), "{class} {property}");
            }
        }
    }
}
