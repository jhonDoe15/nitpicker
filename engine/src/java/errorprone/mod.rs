//! Error Prone checks written for the engine: same check name, line and column as Error Prone reports.
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::Up;
use dispatch::{ANY, BINARY, CALL, CREATION, METHOD};
mod always_throws;
mod annotated;
mod argsel;
mod argsel_algo;
mod argsel_heuristics;
mod argsel_types;
mod assert_throws_fix;
mod assert_throws_minimizer;
mod assert_throws_types;
mod ast_helpers;
mod ban;
mod buffers;
mod built_collections;
mod call_match;
mod capture;
mod casts;
mod catching;
mod collection_types;
mod collections;
mod comments;
mod compare_zero;
mod compiled;
mod constants;
mod depann;
mod dispatch;
mod doc;
mod docparse;
mod docplaced;
mod docref;
mod doctagged;
mod doctags;
mod equality;
mod finally_block;
mod fix_compiles;
mod fix_compiles_writes;
pub mod fixes;
mod float_epsilon;
mod format_annotation;
mod format_string;
mod format_validation;
mod formatter;
mod identifier_data;
mod ignorable;
mod incompatible_argument;
mod inline_me;
pub(in crate::java) mod javac_print;
mod jdk_parse;
mod jdk_values;
mod literals;
mod locking;
mod lookup;
mod missing_fail;
mod missing_fail_parts;
mod modify_source;
mod parameter_comment;
mod parameter_name;
mod profile;
mod record_components;
mod references;
mod reflection;
mod regex;
mod self_assignment;
mod streams;
mod strong_time;
mod sun_api;
mod temporal_fields;
mod text_blocks;
mod truth_expected;
mod truth_implement_chaining;
mod type_shadowing;
mod use_binds;
pub use default_charset::is_ascii_constant_bytes;
pub use equality::equality_skipped;
mod already_checked;
mod already_pure;
mod android_fragments;
mod android_injection;
mod android_strings;
mod annotation_args;
mod annotation_defects;
mod annotation_impl;
mod annotation_misuse;
mod anonymous_class;
mod array_calls;
mod array_values;
mod arrays;
mod assert_order;
mod assert_throws;
mod assertion_failures;
mod assigned;
mod async_nulls;
mod auto_value;
mod auto_value_boxed;
mod auto_value_boxed_parts;
mod auto_value_fields;
mod auto_value_leaks;
mod auto_value_order;
mod bad_instanceof;
mod big_decimal;
mod binary_misc;
mod binder_identity;
mod boxed;
mod boxed_constructor;
mod boxed_fixes;
mod boxed_lock;
mod branches;
mod bug_pattern_naming;
mod builder_defaults;
mod builders;
mod bundle_cast;
mod call_arguments;
pub mod call_audit;
mod call_consts;
mod call_defects;
mod canonical;
mod capital;
mod catch_fail;
mod charsets;
mod cirv_classes;
mod clash;
mod class_declaration_checks;
mod class_names;
mod classes3;
mod collection_self;
mod comparable_checks;
mod compat;
mod compile_constant;
mod conditional_promotion;
mod const_checks;
mod constant_expression_checks;
mod constant_exprs;
mod constant_pattern;
mod constructor_chain;
mod consts;
mod contextual_misc;
mod contracts;
mod dagger_modules;
mod date_format;
mod date_format_constant;
mod dcl;
mod deadlock;
mod decl_checks;
mod declaration_defects;
mod declaration_warnings;
mod dedupe;
pub(super) mod deep;
mod default_charset;
mod descriptor_mixup;
mod do_not_mock;
mod doc_misc;
mod doc_throws;
mod docinline;
mod doclinks;
mod docparams;
#[cfg(test)]
mod doctest;
mod donot;
mod duration_calls;
mod duration_units;
mod equals_broken_for_null;
mod equals_methods;
mod equals_wrong;
mod equalsincompat;
mod expected_exception;
mod exposed_fixes;
mod fieldlocal;
mod finals;
mod fix_helpers;
mod flogger;
mod flogger_args;
mod flogger_calls;
mod flogger_causes;
mod flogger_format;
mod flogger_modifiers;
pub mod flow_nullness;
mod format_checks;
mod framework_assignments;
mod framework_methods;
mod future_outcomes;
mod future_transform;
mod futures;
mod generated;
mod gradle_managed;
mod guarded_by;
mod guarded_writes;
mod guice;
mod hash_code_checks;
mod hierarchy;
mod identity;
mod idents;
mod idents_found;
mod ignored_fix;
mod ignored_matchers;
mod ignored_values;
mod immutable;
mod immutable_known;
mod immutable_set_contains;
mod imports;
mod incompatible_calls;
mod inference;
mod inject_checks;
mod inject_codegen;
mod inject_method_annotations;
mod inject_more;
mod inliner;
mod interrupt_cancels;
mod interrupts;
mod is_loggable;
mod java_quote;
pub(crate) mod java_text;
mod javadoc;
mod jdk_calls;
mod joda_checks;
mod junit3;
mod junit_asserts;
mod junit_cleanups;
mod junit_init;
mod junit_more;
mod junit_runners;
mod junit_tests;
mod keep;
mod kept_inference;
mod kept_wildcards;
mod labels;
mod lambda_function_types;
mod lexical;
mod list_remove;
mod locale;
mod locale_fix;
mod lombok_config;
mod lombok_crashes;
mod lombok_javadoc;
mod lombok_nonnull;
mod lombok_rewrites;
mod lombok_wrapping;
mod matcher_wrapping;
mod may_report;
mod members;
mod method_call_checks;
mod mirror_to_string;
mod misc;
mod misc12;
mod misc_calls;
mod misc_defect_calls;
mod misc_defect_shapes;
mod misformatted_test_data;
mod mock_invocations;
mod mock_unused;
mod mockito_setup;
mod modified_unused;
mod must_be_closed;
mod must_be_closed_fix;
mod mutability;
mod mutability_fix;
mod namefixes;
mod names;
mod naming;
mod naming_external;
mod nested_instanceof;
mod no_allocation;
pub(crate) mod nodes;
mod null_argument;
mod null_branch;
mod null_check_annotations;
mod null_check_gate;
mod null_check_places;
mod null_pointer_tester;
mod null_varargs;
mod nullable_outer;
mod nullaway;
mod nullcheck;
mod nullcompare;
mod nullness_declared;
mod nullness_placement;
mod numeric;
mod numeric_calls;
mod object_to_string;
mod obsolete;
mod obsolete_fix;
mod odd_calls;
mod odd_types;
mod oneof;
mod operators;
mod optional_checks;
mod optional_nulls;
mod outline_none;
mod override_checks;
mod owners;
mod package_location;
mod parcelable_creator;
mod parts;
mod pattern_instanceof;
mod period_checks;
mod plan;
mod positions;
pub(crate) mod processor_audit;
mod processor_shapes;
mod processor_values;
mod proto_build_ignored;
mod proto_builders;
mod proto_checks;
mod protosetter;
mod provides_checks;
mod qualify;
mod random_checks;
mod reach;
mod reach_checks;
mod rect_intersect;
mod recursion;
mod redundant;
mod redundant_null_check;
mod refactor_switch;
mod refactor_switch_fix;
mod reference_choice;
mod renames;
mod restricted;
mod return_from_void;
mod returns;
mod returns_ignored;
mod returns_null_collection;
mod robolectric_shadow;
mod rule_not_run;
mod self_and_stream_calls;
mod self_assertion;
mod self_checks;
mod shadow;
mod shape;
mod signatures;
mod simple;
mod size_join;
mod source_defects;
mod source_text;
mod split_logging;
mod splitter_fix;
mod statement_switch;
mod statements;
mod statics;
mod stmt_defects;
mod strings;
mod strong_byte_string;
mod switch_cases;
mod switch_fixes;
mod switch_hoist;
mod switch_scope;
mod switches;
mod symbol_key;
mod symbols;
mod sync;
mod target;
mod targets;
mod terminating_call;
mod test_parameter;
mod testcode;
mod thread_local_owners;
mod thread_time_checks;
mod threads;
mod three_letter_zones;
mod throws;
mod time;
mod time_checks;
mod time_constants;
mod time_from;
mod time_payload;
mod time_with;
mod timeunit;
pub(crate) mod tokens;
mod tree_kind_checks;
mod tree_to_string;
mod truth_chaining;
mod truth_checks;
mod truth_exactly;
mod truth_types;
mod type_use;
mod types;
mod typevars;
mod tz_data;
mod undefined_equality;
mod unnecessary_async;
mod unnecessary_copy;
mod unnecessary_qualifier;
mod unsafe_calls;
mod unsafe_wildcard;
mod unsafe_wildcard_params;
mod unsafe_wildcard_rule;
mod unsafe_wildcard_taint;
mod unsafe_wildcard_targets;
mod unsafe_wildcard_world;
mod unused;
mod unused_fix;
mod unused_methods;
mod unused_nested;
mod values;
mod varargs;
mod vars;
mod visitor_state;
mod wakelock;
mod zone_ids;

use super::helpers::under_any;
use super::types::project::JavaProject;
use super::types::scope::{FileScope, Resolver};
use crate::engine::source::{ParentTable, SourceFile, children, parent, walk};
use crate::engine::{FileRule, Project, finding::Finding};
use tree_sitter::Node;

/// Whether the file's text can name a suppressing annotation and a `Generated` one: a name written with a Unicode
/// escape can be either.
fn spelled(file: &SourceFile) -> (bool, bool) {
    let escaped = file.text.contains("\\u");
    (
        escaped || file.text.contains("Suppress"),
        escaped || file.text.contains("Generated"),
    )
}

/// What a check gets: the file, its types and a place to report.
pub struct Context<'a> {
    pub resolver: &'a Resolver<'a>,
    /// The run's classes; with Lombok and the build's class directories, their class files too.
    pub project: &'a JavaProject,
    pub file: &'a SourceFile,
    line_starts: Vec<usize>,
    selected: Option<&'a [String]>,
    out: std::cell::RefCell<Vec<Finding>>,
    /// The checks that leave this file to Error Prone: the engine cannot tell what they report here.
    handed: std::cell::RefCell<Vec<&'static str>>,
    /// The class each name in the file stands for, as written and in full: two checks read every name.
    pub named: std::cell::RefCell<std::collections::HashMap<usize, Option<(String, String)>>>,
    /// With Error Prone's `-XepDisableWarningsInGeneratedCode` (`--errorprone-quiet-generated`): the checks at error level,
    /// which still report in generated code.
    quiet_generated: Option<Vec<String>>,
    /// NullAway's annotated packages (`--nullaway-packages` of the request).
    nullaway_packages: Vec<String>,
    /// Error Prone's nullness answers, worked out once per body.
    pub nullness: flow_nullness::Cache,
    /// Whether the file's text names a suppressing annotation and a `Generated` one at all, so `suppressed` can skip
    /// its walk up the tree in files that have neither.
    spelled: (bool, bool),
    /// Per check, whether a `@SuppressWarnings` on each node climbed so far or around it names the check, so checks
    /// that ask at every node of a deep expression do not each climb to the root.
    suppressions: std::cell::RefCell<std::collections::HashMap<String, std::collections::HashMap<usize, bool>>>,
    /// How many tokens each node asked about holds, and whether it is a constant expression: IdentityBinaryExpression
    /// asks about both sides of every operator of a chain.
    pub token_counts: std::cell::RefCell<std::collections::HashMap<usize, usize>>,
    pub constant_nodes: std::cell::RefCell<std::collections::HashMap<usize, bool>>,
    pub initializers: consts::Initializers,
    final_constants: std::cell::RefCell<std::collections::HashMap<usize, bool>>,
    /// The file's local declarations by name, built once: checks ask for the symbol of many names.
    scopes: crate::java::javac::locals::Scopes<'a>,
    /// Per class, where each of its methods sits by name and parameter count: checks look up the declaration of every
    /// method, which must not scan all methods of a class with thousands of them each time.
    method_slots: std::cell::RefCell<std::collections::HashMap<String, std::rc::Rc<MethodSlots>>>,
    /// The initializers of the constant fields written in this file, by class and field name.
    constants: std::collections::HashMap<(String, String), Node<'a>>,
}

/// The positions in `ClassInfo::methods` of the methods with each name and parameter count, in their order there.
pub type MethodSlots = std::collections::HashMap<(String, usize), Vec<usize>>;

impl<'a> Context<'a> {
    /// A context for one file, reporting the `selected` checks (all when `None`).
    pub fn of(
        resolver: &'a Resolver<'a>,
        project: &'a JavaProject,
        file: &'a SourceFile,
        selected: Option<&'a [String]>,
    ) -> Self {
        let mut line_starts = vec![0];
        line_starts.extend(
            file.text
                .bytes()
                .enumerate()
                .filter(|(_, byte)| *byte == b'\n')
                .map(|(at, _)| at + 1),
        );
        let scopes = crate::java::javac::locals::Scopes::of(file, file.tree.root_node());
        let constants = consts::in_file(resolver, file, scopes.field_declarations());
        Context {
            resolver,
            project,
            file,
            line_starts,
            selected,
            out: std::cell::RefCell::new(Vec::new()),
            handed: std::cell::RefCell::new(Vec::new()),
            named: std::cell::RefCell::new(std::collections::HashMap::new()),
            quiet_generated: generated::quiet_checks(&project.request),
            nullaway_packages: project.request.names("--nullaway-packages").unwrap_or_default(),
            nullness: Default::default(),
            spelled: spelled(file),
            suppressions: Default::default(),
            token_counts: Default::default(),
            constant_nodes: Default::default(),
            initializers: Default::default(),
            final_constants: Default::default(),
            scopes,
            method_slots: Default::default(),
            constants,
        }
    }

    /// Where the methods of the class sit by name and parameter count, worked out once per class and file.
    pub fn method_slots(&self, owner: &str, info: &crate::java::types::model::ClassInfo) -> std::rc::Rc<MethodSlots> {
        if let Some(found) = self.method_slots.borrow().get(owner) {
            return found.clone();
        }
        let mut slots = MethodSlots::new();
        for (at, method) in info.methods.iter().enumerate() {
            slots
                .entry((method.name.clone(), method.parameters.len()))
                .or_default()
                .push(at);
        }
        let slots = std::rc::Rc::new(slots);
        self.method_slots.borrow_mut().insert(owner.to_string(), slots.clone());
        slots
    }

    /// The local variables and pattern variables of the whole file, shared by every check.
    pub fn scopes(&self) -> &crate::java::javac::locals::Scopes<'a> {
        &self.scopes
    }

    /// Reports at a byte offset. The column is javac's: UTF-16 units, a tab moves to the next multiple of eight.
    pub fn report(&self, check: &'static str, matched: Node, offset: usize, message: &str) {
        if self
            .selected
            .as_ref()
            .is_some_and(|names| !names.iter().any(|name| name == check))
        {
            return;
        }
        if self.suppressed(check, matched) {
            return;
        }
        self.report_always(check, offset, message);
    }
    /// Leaves the check in this file to Error Prone, unless a `@SuppressWarnings` around the node turns it off there.
    pub fn hand_back(&self, check: &'static str, node: Node) {
        if self.suppressed(check, node)
            || self.skipped(check)
            || self
                .selected
                .as_ref()
                .is_some_and(|names| !names.iter().any(|name| name == check))
        {
            return;
        }
        self.hand_back_unchecked(check);
    }
    fn hand_back_unchecked(&self, check: &str) {
        let known = check_names().find(|name| *name == check);
        let Some(check) = known else { return };
        let mut handed = self.handed.borrow_mut();
        if !handed.contains(&check) {
            handed.push(check);
        }
    }
    /// Reports with Error Prone's "Did you mean" sentence for the check's suggested fixes.
    pub fn report_fixed(&self, check: &'static str, matched: Node, offset: usize, message: &str, fixes: &[fixes::Fix]) {
        if self
            .selected
            .as_ref()
            .is_some_and(|names| !names.iter().any(|name| name == check))
            || self.suppressed(check, matched)
        {
            return;
        }
        self.report_always(
            check,
            offset,
            &format!("{message}{}", fixes::sentence(&self.file.text, fixes)),
        );
    }
    /// Reports at a raw position with the sentence for the fixes, without looking for a suppression.
    pub fn report_always_fixed(&self, check: &'static str, offset: usize, message: &str, fixes: &[fixes::Fix]) {
        self.report_always(
            check,
            offset,
            &format!("{message}{}", fixes::sentence(&self.file.text, fixes)),
        );
    }
    /// Reports without looking for a suppression: some checks report from the file as a whole.
    pub fn report_always(&self, check: &'static str, offset: usize, message: &str) {
        if self
            .selected
            .as_ref()
            .is_some_and(|names| !names.iter().any(|name| name == check))
            || self.skipped(check)
        {
            return;
        }
        if self.quiet_in_generated(check) {
            if generated::whole_file(self) {
                return;
            }
            if generated::around_offset(self, offset) {
                self.hand_back(check, self.file.tree.root_node());
            }
        }
        let (line, column) = self.line_column(offset);
        self.out.borrow_mut().push(Finding {
            file: self.file.path.clone(),
            line,
            column,
            rule: check.to_string(),
            message: format!("[{check}] {message}"),
            symbol: None,
            priority: None,
            arguments: CLASS_EXEMPTED
                .contains(&check)
                .then(|| self.class_annotations(offset))
                .filter(|names| !names.is_empty()),
            end: None,
        });
    }
    /// Reports without a position, as Error Prone does for a tree javac made up: line and column 0 stand for none.
    pub fn report_unplaced(&self, check: &'static str, message: &str) {
        if self
            .selected
            .as_ref()
            .is_some_and(|names| !names.iter().any(|name| name == check))
            || self.skipped(check)
        {
            return;
        }
        if self.quiet_in_generated(check) && generated::whole_file(self) {
            return;
        }
        let message = format!("[{check}] {message}");
        self.out.borrow_mut().push(Finding {
            file: self.file.path.clone(),
            line: 0,
            column: 0,
            rule: check.to_string(),
            message,
            symbol: None,
            priority: None,
            arguments: None,
            end: None,
        });
    }
    /// The annotations of the classes around an offset, innermost class first, each followed by the annotations on its
    /// own declaration, the way Error Prone's runner lists them: full names, without `java.lang.annotation`.
    fn class_annotations(&self, offset: usize) -> Vec<String> {
        let mut names = Vec::new();
        let mut current = self.file.tree.root_node().descendant_for_byte_range(offset, offset);
        while let Some(node) = current {
            if CLASS_KINDS.contains(&node.kind()) {
                self.add_annotations(self.resolver.annotation_names(node), &mut names);
            }
            current = node.up();
        }
        names
    }
    fn add_annotations(&self, found: Vec<String>, names: &mut Vec<String>) {
        for name in found {
            if name.starts_with("java.lang.annotation.") || names.contains(&name) {
                continue;
            }
            names.push(name.clone());
            let above = self
                .resolver
                .index
                .get(&name)
                .map(|info| info.class_annotations.clone())
                .unwrap_or_default();
            self.add_annotations(above, names);
        }
    }
    /// Whether the run compiles test-only code: Error Prone's `-XepCompilingTestOnlyCode`.
    pub fn test_only(&self) -> bool {
        self.resolver.index.test_only
    }
    /// Whether Error Prone drops the check's findings in generated code: below error level, with the option on.
    fn quiet_in_generated(&self, check: &str) -> bool {
        self.quiet_generated
            .as_ref()
            .is_some_and(|errors| !errors.iter().any(|name| name == check))
    }
    fn skipped(&self, check: &str) -> bool {
        skipped_on(self.test_only(), check)
    }
    /// Whether the node or a declaration around it carries `@SuppressWarnings` with the check's name or "all", or
    /// the check is quiet in generated code and the node is in some.
    pub fn suppressed(&self, check: &str, node: Node) -> bool {
        if self.spelled.1 && self.quiet_in_generated(check) {
            match generated::within(self, node) {
                generated::Marked::Yes => return true,
                generated::Marked::Unsure => self.hand_back_unchecked(check),
                generated::Marked::No => {}
            }
        }
        if !self.spelled.0 {
            return false;
        }
        let mut answers = self.suppressions.borrow_mut();
        let known = answers.entry(check.to_string()).or_default();
        let mut climbed = Vec::new();
        let mut current = Some(node);
        let mut found = false;
        while let Some(at) = current {
            if let Some(answer) = known.get(&at.id()) {
                found = *answer;
                break;
            }
            climbed.push(at.id());
            if DECLARATIONS.contains(&at.tag())
                && self
                    .suppress_strings(at)
                    .iter()
                    .any(|name| name == check || name == "all" || ALT_NAMES.contains(&(check, name.as_str())))
            {
                found = true;
                break;
            }
            current = parent(at);
        }
        for id in climbed {
            known.insert(id, found);
        }
        found
    }
    pub(super) fn suppress_strings(&self, declaration: Node) -> Vec<String> {
        let mut names = Vec::new();
        let Some(modifiers) = crate::java::helpers::modifiers(declaration) else {
            return names;
        };
        for annotation in children(modifiers) {
            if annotation.kind() != "annotation" {
                continue;
            }
            let name = annotation
                .child_by_field_name("name")
                .map(|name| self.text(name))
                .unwrap_or_default();
            if !matches!(
                name,
                "SuppressWarnings" | "java.lang.SuppressWarnings" | "SuppressLint" | "android.annotation.SuppressLint"
            ) {
                continue;
            }
            let Some(arguments) = annotation.child_by_field_name("arguments") else {
                continue;
            };
            walk(arguments, |part| {
                if part.kind() == "string_literal" {
                    if let Some(value) = crate::java::types::expr::literal_text(self.file, part) {
                        names.push(value);
                    }
                }
            });
        }
        names
    }
    /// javac's line and column of a byte offset, from one: UTF-16 units, a tab moves to the next multiple of eight.
    pub fn line_column(&self, offset: usize) -> (usize, usize) {
        let line = self.line_of(offset);
        let mut column = 0usize;
        for character in self.file.text[self.line_starts[line]..offset].chars() {
            column = if character == '\t' {
                column / 8 * 8 + 8
            } else {
                column + character.len_utf16()
            };
        }
        (line + 1, column + 1)
    }
    /// The line of a byte offset, from zero.
    pub fn line_of(&self, offset: usize) -> usize {
        self.line_starts.partition_point(|start| *start <= offset) - 1
    }
    pub fn text(&self, node: Node) -> &str {
        self.file.text_of(node)
    }
}

pub const DECLARATIONS: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "annotation_type_declaration",
    "method_declaration",
    "constructor_declaration",
    "compact_constructor_declaration",
    "field_declaration",
    "constant_declaration",
    "local_variable_declaration",
    "formal_parameter",
    "spread_parameter",
    "enum_constant",
    "annotation_type_element_declaration",
    "catch_formal_parameter",
    "resource",
    "enhanced_for_statement",
    "record_pattern_component",
];

fn skipped_on(test_only: bool, check: &str) -> bool {
    test_only && NOT_ON_TEST_ONLY.contains(&check)
}

type Check = fn(&Context, Node);

/// Every name a check of the engine reports under, the main name of each check first.
pub fn check_names() -> impl Iterator<Item = &'static str> {
    CHECKS
        .iter()
        .map(|(names, ..)| names)
        .chain(FILE_CHECKS.iter().map(|(names, _)| names))
        .flat_map(|names| names.iter().copied())
}

/// The names of each check, its main name first.
pub fn checks() -> impl Iterator<Item = &'static [&'static str]> {
    CHECKS
        .iter()
        .map(|(names, ..)| *names)
        .chain(FILE_CHECKS.iter().map(|(names, _)| *names))
}

/// Each check with the names it reports under: a run that selects checks skips the others.
const CHECKS: &[(&[&str], Check, &[&str])] = &[
    (&["PeriodTimeMath"], incompatible_calls::period_time_math, CALL),
    (
        &["ArrayFillIncompatibleType"],
        incompatible_calls::array_fill_incompatible_type,
        CALL,
    ),
    (&["IsInstanceOfClass"], incompatible_calls::is_instance_of_class, CALL),
    (
        &["FuturesGetCheckedIllegalExceptionType"],
        incompatible_calls::futures_get_checked_illegal_exception_type,
        CALL,
    ),
    (&["JUnit3TestNotRun"], junit3::junit3_test_not_run, METHOD),
    (&["DeadException"], junit3::dead_exception, CREATION),
    (&["ForOverride"], override_checks::for_override_invocation, CALL),
    (&["ForOverride"], override_checks::for_override_method, METHOD),
    (
        &["MissingSuperCall"],
        override_checks::missing_super_call_annotation,
        &["annotation", "marker_annotation"],
    ),
    (
        &["MissingSuperCall"],
        override_checks::missing_super_call_method,
        METHOD,
    ),
    (
        &["FunctionalInterfaceMethodChanged"],
        override_checks::functional_interface_method_changed,
        METHOD,
    ),
    (
        &["BadAnnotationImplementation"],
        annotation_impl::bad_annotation_implementation,
        ANY,
    ),
    (
        &["FloggerSplitLogStatement"],
        split_logging::flogger_split_log_statement,
        ANY,
    ),
    (
        &["ConditionalExpressionNumericPromotion"],
        conditional_promotion::conditional_expression_numeric_promotion,
        &["ternary_expression"],
    ),
    (&["MixedDescriptors"], descriptor_mixup::mixed_descriptors, CALL),
    (
        &["AutoValueBuilderDefaultsInConstructor"],
        builder_defaults::auto_value_builder_defaults_in_constructor,
        &["constructor_declaration"],
    ),
    (
        &["AndroidInjectionBeforeSuper"],
        android_injection::android_injection_before_super,
        METHOD,
    ),
    (&["MissingTestCall"], terminating_call::missing_test_call, METHOD),
    (&["OperatorPrecedence"], operators::operator_precedence, ANY),
    (&["ReferenceEquality"], operators::reference_equality, BINARY),
    (
        &["MemorySegmentReferenceEquality"],
        operators::memory_segment_reference_equality,
        BINARY,
    ),
    (
        &["UngroupedOverloads"],
        members::ungrouped_overloads,
        &[
            "AnnotationTypeBody",
            "ClassBody",
            "EnumBody",
            "ModelAttribute",
            "RecordBody",
            "RequestBody",
            "RequestPart",
            "annotation_type_body",
            "class_body",
            "compact_constructor_declaration",
            "constructor_declaration",
            "enum_body",
            "enum_body_declarations",
            "interface_body",
            "lambda_expression",
            "method_declaration",
            "static_initializer",
        ],
    ),
    (&["MissingOverride"], members::missing_override, ANY),
    (
        &["PrivateConstructorForUtilityClass"],
        members::private_constructor_for_utility_class,
        &["class_declaration"],
    ),
    (
        &["InconsistentOverloads"],
        members::inconsistent_overloads,
        &[
            "AnnotationTypeBody",
            "ClassBody",
            "EnumBody",
            "ModelAttribute",
            "RecordBody",
            "RequestBody",
            "RequestPart",
            "annotation_type_body",
            "class_body",
            "compact_constructor_declaration",
            "constructor_declaration",
            "enum_body",
            "enum_body_declarations",
            "interface_body",
            "lambda_expression",
            "method_declaration",
            "static_initializer",
        ],
    ),
    (&["BuilderReturnThis"], members::builder_return_this, METHOD),
    (&["EffectivelyPrivate"], members::effectively_private, ANY),
    (&["MissingBraces"], simple::missing_braces, ANY),
    (&["EmptyCatch"], simple::empty_catch, ANY),
    (
        &["NonFinalStaticField"],
        simple::non_final_static_field,
        &["field_declaration"],
    ),
    (
        &["ThrowSpecificExceptions"],
        simple::throw_specific_exceptions,
        CREATION,
    ),
    (&["SystemOut"], simple::system_out, ANY),
    (&["JavaUtilDate"], simple::java_util_date, ANY),
    (&["StringCaseLocaleUsage"], simple::string_case_locale_usage, CALL),
    (&["AssertFalse"], values::assert_false, &["assert_statement"]),
    (&["EnumOrdinal"], values::enum_ordinal, ANY),
    (&["VoidUsed"], values::void_used, ANY),
    (
        &["ObjectEqualsForPrimitives"],
        values::object_equals_for_primitives,
        CALL,
    ),
    (&["UnnecessaryParentheses"], values::unnecessary_parentheses, ANY),
    (&["UnusedException"], values::unused_exception, &["catch_clause"]),
    (&["StringSplitter"], values::string_splitter, CALL),
    (&["JdkObsolete"], obsolete::jdk_obsolete, ANY),
    (&["BooleanLiteral"], targets::boolean_literal, ANY),
    (&["IdentifierName"], naming::identifier_name, ANY),
    (
        &[
            "EmptyBlockTag",
            "MissingSummary",
            "InvalidBlockTag",
            "UnescapedEntity",
            "EscapedEntity",
            "InvalidInlineTag",
            "InvalidThrows",
            "InvalidParam",
            "InvalidLink",
            "MalformedInlineTag",
            "PreferThrowsTag",
            "InvalidSnippet",
            "InvalidThrowsLink",
            "UnrecognisedJavadocTag",
            "UrlInSee",
            "InheritDoc",
        ],
        javadoc::javadoc,
        ANY,
    ),
    (&["AnnotationPosition"], annotated::annotation_position, ANY),
    (&["RedundantOverride"], redundant::redundant_override, METHOD),
    (
        &["CheckedExceptionNotThrown"],
        throws::checked_exception_not_thrown,
        &["constructor_declaration", "method_declaration"],
    ),
    (&["CheckReturnValue"], returns::check_return_value, ANY),
    (
        &["MultiVariableDeclaration"],
        statements::multi_variable_declaration,
        ANY,
    ),
    (
        &["ArrayRecordComponent"],
        statements::array_record_component,
        &["record_declaration"],
    ),
    (
        &["ReturnAtTheEndOfVoidFunction"],
        statements::return_at_the_end_of_void_function,
        ANY,
    ),
    (
        &["AssignmentExpression"],
        statements::assignment_expression,
        &["assignment_expression"],
    ),
    (
        &["ProtectedMembersInFinalClass"],
        statements::protected_members_in_final_class,
        ANY,
    ),
    (&["UnnecessarySemicolon"], statements::unnecessary_semicolon, ANY),
    (
        &["RedundantThrows"],
        statements::redundant_throws,
        &["constructor_declaration", "method_declaration"],
    ),
    (
        &["UnnecessaryBoxedAssignment"],
        assigned::unnecessary_boxed_assignment,
        ANY,
    ),
    (&["IntLongMath"], assigned::int_long_math, ANY),
    (
        &["InitializeInline"],
        assigned::initialize_inline,
        &["local_variable_declaration"],
    ),
    (&["ExposedPrivateType"], signatures::exposed_private_type, ANY),
    (
        &["PreferJavaTimeOverload"],
        time::prefer_java_time_overload,
        &["explicit_constructor_invocation", "method_invocation"],
    ),
    (&["DefaultLocale"], locale::default_locale, ANY),
    (
        &["MixedMutabilityReturnType"],
        mutability::mixed_mutability_return_type,
        METHOD,
    ),
    (
        &["InterruptedExceptionSwallowed"],
        interrupts::interrupted_exception_swallowed,
        &["try_statement", "try_with_resources_statement"],
    ),
    (&["FutureReturnValueIgnored"], futures::future_return_value_ignored, ANY),
    (&["ImmutableEnumChecker"], immutable::immutable_enum_checker, ANY),
    (
        &["ImmutableAnnotationChecker"],
        immutable::entry::immutable_annotation_checker,
        ANY,
    ),
    (&["Immutable"], immutable::checker::immutable_checker, ANY),
    (
        &["TypeParameterNaming"],
        names::type_parameter_naming,
        &["type_parameter"],
    ),
    (&["WildcardImport"], names::wildcard_import, &["program"]),
    (&["SameNameButDifferent"], names::same_name_but_different, &["program"]),
    (&["DifferentNameButSame"], names::different_name_but_same, &["program"]),
    (
        &["UnnecessarilyFullyQualified"],
        names::unnecessarily_fully_qualified,
        &["program"],
    ),
    (
        &["SuppressWarningsWithoutExplanation"],
        names::suppress_warnings_without_explanation,
        &["annotation"],
    ),
    (
        &["TypeParameterUnusedInFormals"],
        names::type_parameter_unused_in_formals,
        METHOD,
    ),
    (
        &["EqualsHashCode"],
        equals_methods::equals_hash_code,
        &["class_declaration", "object_creation_expression"],
    ),
    (&["EqualsUsingHashCode"], equals_methods::equals_using_hash_code, CALL),
    (
        &["ThrowableEqualsHashCode"],
        equals_methods::throwable_equals_hash_code,
        METHOD,
    ),
    (&["NonOverridingEquals"], equals_methods::non_overriding_equals, METHOD),
    (&["ThreadLocalUsage"], threads::thread_local_usage, CREATION),
    (&["ThreadPriorityCheck"], threads::thread_priority_check, CALL),
    (&["WaitNotInLoop"], threads::wait_not_in_loop, CALL),
    (
        &["InputStreamSlowMultibyteRead"],
        threads::input_stream_slow_multibyte_read,
        &["class_declaration", "object_creation_expression"],
    ),
    (&["DoubleCheckedLocking"], dcl::double_checked_locking, ANY),
    (&["ObjectsHashCodePrimitive"], misc::objects_hash_code_primitive, CALL),
    (
        &["LogicalAssignment"],
        misc::logical_assignment,
        &["do_statement", "for_statement", "if_statement", "while_statement"],
    ),
    (&["ArrayAsKeyOfSetOrMap"], misc::array_as_key_of_set_or_map, ANY),
    (
        &["ComputeIfAbsentAmbiguousReference"],
        misc::compute_if_absent_ambiguous_reference,
        CALL,
    ),
    (&["VariableNameSameAsType"], shadow::variable_name_same_as_type, ANY),
    (
        &["ClassNamedLikeTypeParameter"],
        shadow::class_named_like_type_parameter,
        &[
            "annotation_type_declaration",
            "class_declaration",
            "enum_declaration",
            "interface_declaration",
            "record_declaration",
        ],
    ),
    (
        &["TypeParameterShadowing"],
        shadow::type_parameter_shadowing,
        &[
            "annotation_type_declaration",
            "class_declaration",
            "constructor_declaration",
            "enum_declaration",
            "interface_declaration",
            "method_declaration",
            "record_declaration",
        ],
    ),
    (
        &["StaticQualifiedUsingExpression"],
        statics::static_qualified_using_expression,
        &["field_access", "method_invocation"],
    ),
    (
        &["UnnecessaryCheckNotNull"],
        nullcheck::unnecessary_check_not_null,
        CALL,
    ),
    (&["DoNotCall"], donot::do_not_call_method, METHOD),
    (&["DoNotCall"], donot::do_not_call_use, ANY),
    (&["TimeUnitMismatch"], timeunit::time_unit_mismatch, ANY),
    (&["AvoidValueSetter"], protosetter::avoid_value_setter, CALL),
    (
        &["ImpossibleNullComparison"],
        nullcompare::impossible_null_comparison,
        ANY,
    ),
    (&["NullAway"], nullaway::null_away, &["program"]),
    (
        &["RequireExplicitNullMarking"],
        nullaway::marking::require_explicit_null_marking,
        ANY,
    ),
    (
        &["JSpecifyUnrecognizedAnnotationLocation"],
        nullaway::locations::unrecognized_annotation_location,
        ANY,
    ),
    (&["BanClassLoader"], ban::ban_class_loader, ANY),
    (&["BanJNDI"], ban::ban_jndi, CALL),
    (&["SystemExitOutsideMain"], ban::system_exit_outside_main, CALL),
    (&["ExtendsObject"], ban::extends_object, &["type_parameter"]),
    (&["Finally"], finally_block::finally, ANY),
    (&["CompareToZero"], compare_zero::compare_to_zero, CALL),
    (
        &["SynchronizeOnNonFinalField"],
        locking::synchronize_on_non_final_field,
        &["synchronized_statement"],
    ),
    (&["LockNotBeforeTry"], locking::lock_not_before_try, ANY),
    (&["DepAnn"], depann::dep_ann, ANY),
    (
        &["FloatingPointLiteralPrecision"],
        literals::floating_point_literal_precision,
        &["decimal_floating_point_literal"],
    ),
    (
        &["StaticAssignmentOfThrowable"],
        constants::static_assignment_of_throwable,
        ANY,
    ),
    (
        &["ModifyCollectionInEnhancedForLoop"],
        collections::modify_collection_in_enhanced_for_loop,
        CALL,
    ),
    (&["SelfAssignment"], self_assignment::self_assignment, ANY),
    (&["UnnecessarilyUsedValue"], ignorable::unnecessarily_used_value, ANY),
    (
        &["StreamResourceLeak"],
        streams::stream_resource_leak,
        &["constructor_declaration", "method_declaration"],
    ),
    (&["ByteBufferBackingArray"], buffers::byte_buffer_backing_array, CALL),
    (&["ClassNewInstance"], reflection::class_new_instance, CALL),
    (&["ParameterComment"], parameter_comment::parameter_comment, ANY),
    (&["ParameterName"], parameter_name::parameter_name, ANY),
    (
        &["StringConcatToTextBlock"],
        text_blocks::string_concat_to_text_block,
        ANY,
    ),
    (
        &["UnnecessaryMethodReference"],
        references::unnecessary_method_reference,
        &["method_reference"],
    ),
    (
        &["AmbiguousMethodReference"],
        references::ambiguous_method_reference,
        ANY,
    ),
    (&["NegativeBoolean"], lexical::negative_boolean, ANY),
    (
        &["NegativeBoolean"],
        lexical::negative_boolean_for_each,
        &["enhanced_for_statement"],
    ),
    (&["ShortCircuitBoolean"], lexical::short_circuit_boolean, BINARY),
    (
        &["RedundantControlFlow"],
        lexical::redundant_control_flow,
        &["continue_statement"],
    ),
    (
        &["LoopOverCharArray"],
        lexical::loop_over_char_array,
        &["enhanced_for_statement"],
    ),
    (&["HidingField"], types::hiding_field, ANY),
    (&["AvoidCommonTypeNames"], types::avoid_common_type_names, ANY),
    (
        &["UnnecessaryLongToIntConversion"],
        types::unnecessary_long_to_int,
        CALL,
    ),
    (&["LiteByteStringUtf8"], types::lite_byte_string_utf8, CALL),
    (&["FallThrough"], reach_checks::fall_through, ANY),
    (&["MissingDefault"], reach_checks::missing_default, ANY),
    (&["SwitchDefault"], reach_checks::switch_default, ANY),
    (
        &["ReachabilityFenceUsage"],
        reach_checks::reachability_fence_usage,
        CALL,
    ),
    (&["WrongOneof"], oneof::wrong_oneof, &["switch_expression"]),
    (
        &["PatternMatchingInstanceof"],
        pattern_instanceof::pattern_matching_instanceof,
        &["instanceof_expression"],
    ),
    (
        &["MultipleNullnessAnnotations", "NullablePrimitive", "NullableWildcard"],
        nullness_placement::annotated_type_checks,
        ANY,
    ),
    (
        &[
            "MultipleNullnessAnnotations",
            "NullablePrimitive",
            "NullablePrimitiveArray",
            "NullableVoid",
        ],
        nullness_declared::declaration_checks,
        ANY,
    ),
    (
        &["NullableTypeParameter"],
        nullness_placement::nullable_type_parameter,
        &["type_parameter"],
    ),
    (&["URLEqualsHashCode"], types::url_equals_hash_code, ANY),
    (&["UnusedTypeParameter"], types::unused_type_parameter, ANY),
    (&["StringCharset"], strings::string_charset, ANY),
    (
        &["FunctionalInterfaceClash"],
        clash::functional_interface_clash,
        &[
            "class_declaration",
            "enum_declaration",
            "interface_declaration",
            "object_creation_expression",
            "record_declaration",
        ],
    ),
    (&["NonCanonicalType"], canonical::non_canonical_type, ANY),
    (&["DefaultCharset"], default_charset::default_charset, ANY),
    (
        &["UnnecessaryStringBuilder"],
        builders::unnecessary_string_builder,
        CREATION,
    ),
    (
        &["UnsynchronizedOverridesSynchronized"],
        sync::unsynchronized_overrides_synchronized,
        METHOD,
    ),
    (&["UndefinedEquals"], strings::undefined_equals, CALL),
    (
        &["DoubleBraceInitialization"],
        built_collections::double_brace_initialization,
        CREATION,
    ),
    (&["UnsafeLocaleUsage"], unsafe_calls::unsafe_locale_usage, ANY),
    (&["BanSerializableRead"], unsafe_calls::ban_serializable_read, CALL),
    (&["Interruption"], unsafe_calls::interruption, CALL),
    (&["IdentityHashMapUsage"], unsafe_calls::identity_hash_map_usage, ANY),
    (&["LongDoubleConversion"], numeric::long_double_conversion, CALL),
    (&["NarrowCalculation"], numeric::narrow_calculation, BINARY),
    (&["BoxedPrimitiveEquality"], equality::boxed_primitive_equality, BINARY),
    (&["OptionalEquality"], equality::optional_equality, BINARY),
    (
        &["EqualsBrokenForNull"],
        equals_broken_for_null::equals_broken_for_null,
        METHOD,
    ),
    (
        &["ExplicitArrayForVarargs"],
        varargs::explicit_array_for_varargs,
        &["method_invocation", "object_creation_expression"],
    ),
    (&["BoxingComparator"], varargs::boxing_comparator, CALL),
    (&["MixedArrayDimensions"], arrays::mixed_array_dimensions, ANY),
    (
        &["MutablePublicArray"],
        arrays::mutable_public_array,
        &["constant_declaration", "field_declaration"],
    ),
    (
        &["UnnecessaryStaticImport"],
        imports::unnecessary_static_import,
        &["import_declaration"],
    ),
    (&["BadImport"], imports::bad_import, &["import_declaration"]),
    (&["TypeParameterQualifier"], classes3::type_parameter_qualifier, ANY),
    (
        &["OverrideThrowableToString"],
        classes3::override_throwable_to_string,
        METHOD,
    ),
    (
        &["TryWithResourcesVariable"],
        classes3::try_with_resources_variable,
        &["try_with_resources_statement"],
    ),
    (&["NonAtomicVolatileUpdate"], classes3::non_atomic_volatile_update, ANY),
    (
        &["ClassCanBeStatic"],
        classes3::class_can_be_static,
        &["class_declaration"],
    ),
    (
        &["InconsistentCapitalization"],
        capital::inconsistent_capitalization,
        ANY,
    ),
    (
        &["MissingCasesInEnumSwitch"],
        switches::missing_cases_in_enum_switch,
        &["switch_expression"],
    ),
    (
        &["StatementSwitchToExpressionSwitch"],
        statement_switch::statement_switch_to_expression_switch,
        &["switch_expression"],
    ),
    (
        &["RefactorSwitch"],
        refactor_switch::refactor_switch,
        &["switch_expression"],
    ),
    (
        &["ReturnsNullCollection"],
        returns_null_collection::returns_null_collection,
        &["return_statement"],
    ),
    (
        &["EqualsIncompatibleType"],
        equalsincompat::equals_incompatible_type,
        CALL,
    ),
    (
        &["ClassInitializationDeadlock"],
        deadlock::class_initialization_deadlock,
        &[
            "class_declaration",
            "enum_declaration",
            "interface_declaration",
            "record_declaration",
        ],
    ),
    (
        &["CatchAndPrintStackTrace"],
        catching::catch_and_print_stack_trace,
        &["catch_clause"],
    ),
    (
        &["InterruptedInCatchBlock"],
        catching::interrupted_in_catch_block,
        &["catch_clause"],
    ),
    (
        &["LabelledBreakTarget"],
        catching::labelled_break_target,
        &["labeled_statement"],
    ),
    (&["Finalize"], catching::finalize, METHOD),
    (
        &["ArgumentSelectionDefectChecker"],
        argsel::argument_selection_defect,
        &[
            "enum_constant",
            "explicit_constructor_invocation",
            "method_invocation",
            "object_creation_expression",
            "record_pattern",
        ],
    ),
    (&["FloatCast"], casts::float_cast, &["cast_expression"]),
    (
        &["UnsafeReflectiveConstructionCast"],
        casts::unsafe_reflective_construction_cast,
        &["cast_expression"],
    ),
    (&["ArrayToString"], array_values::array_to_string, ANY),
    (&["ArrayHashCode"], array_values::array_hash_code, CALL),
    (&["EqualsNull"], misc_calls::equals_null, ANY),
    (&["GetClassOnClass"], misc_calls::get_class_on_class, CALL),
    (&["HashtableContains"], misc_calls::hashtable_contains, CALL),
    (
        &["UnnecessaryTypeArgument"],
        misc_calls::unnecessary_type_argument,
        &["method_invocation", "object_creation_expression"],
    ),
    (&["DuplicateBranches"], branches::duplicate_branches, ANY),
    (
        &["IdentityBinaryExpression"],
        branches::identity_binary_expression,
        BINARY,
    ),
    (
        &["ComparisonContractViolated"],
        contracts::comparison_contract_violated,
        METHOD,
    ),
    (&["DistinctVarargsChecker"], contracts::distinct_varargs, CALL),
    (&["UnnecessaryOptionalGet"], contracts::unnecessary_optional_get, CALL),
    (
        &["CollectionUndefinedEquality"],
        undefined_equality::collection_undefined_equality,
        CALL,
    ),
    (
        &["UnnecessaryAsync"],
        unnecessary_async::unnecessary_async,
        &["local_variable_declaration"],
    ),
    (&["ReturnFromVoid"], return_from_void::return_from_void, METHOD),
    (
        &["UnnecessaryAnonymousClass"],
        anonymous_class::unnecessary_anonymous_class,
        &["field_declaration"],
    ),
    (&["ModifiedButNotUsed"], modified_unused::modified_but_not_used, ANY),
    (&["IntLiteralCast"], decl_checks::int_literal_cast, &["cast_expression"]),
    (
        &["PublicApiNamedStreamShouldReturnStream"],
        decl_checks::public_api_named_stream,
        METHOD,
    ),
    (
        &["StaticAssignmentInConstructor"],
        decl_checks::static_assignment_in_constructor,
        &["compact_constructor_declaration", "constructor_declaration"],
    ),
    (&["EqualsUnsafeCast"], decl_checks::equals_unsafe_cast, METHOD),
    (&["TimeUnitConversionChecker"], time_checks::time_unit_conversion, CALL),
    (
        &["JavaTimeDefaultTimeZone"],
        time_checks::java_time_default_time_zone,
        CALL,
    ),
    (
        &["JavaDurationGetSecondsGetNano"],
        time_checks::duration_get_seconds_get_nano,
        ANY,
    ),
    (
        &["JavaDurationGetSecondsToToSeconds"],
        time_checks::duration_get_seconds_to_seconds,
        ANY,
    ),
    (&["ObjectToString"], object_to_string::object_to_string, ANY),
    (&["StreamToString"], object_to_string::stream_to_string, ANY),
    (&["LiteProtoToString"], object_to_string::lite_proto_to_string, ANY),
    (
        &["ImplementAssertionWithChaining"],
        truth_implement_chaining::implement_assertion_with_chaining,
        &["if_statement"],
    ),
    (
        &["LambdaFunctionalInterface"],
        lambda_function_types::lambda_functional_interface,
        &["constructor_declaration", "method_declaration"],
    ),
    (
        &["UnnecessaryQualifier"],
        unnecessary_qualifier::unnecessary_qualifier,
        ANY,
    ),
    (&["TruthIncompatibleType"], truth_types::truth_incompatible_type, CALL),
    (&["SymbolToString"], object_to_string::symbol_to_string, ANY),
    (&["TypeToString"], object_to_string::type_to_string, ANY),
    (
        &["CompileTimeConstant"],
        compile_constant::compile_time_constant_check,
        ANY,
    ),
    (
        &["ConstantPatternCompile"],
        constant_pattern::constant_pattern_compile,
        ANY,
    ),
    (&["ReturnValueIgnored"], returns_ignored::return_value_ignored, ANY),
    (
        &["FuzzyEqualsShouldNotBeUsedInEqualsMethod"],
        odd_calls::fuzzy_equals_in_equals,
        CALL,
    ),
    (&["GetClassOnAnnotation"], odd_calls::get_class_on_annotation, CALL),
    (&["IndexOfChar"], odd_calls::index_of_char, CALL),
    (
        &["InexactVarargsConditional"],
        odd_calls::inexact_varargs_conditional,
        CALL,
    ),
    (&["IdentityHashMapBoxing"], odd_calls::identity_hash_map_boxing, ANY),
    (&["FloggerLogString"], flogger::flogger_log_string, CALL),
    (
        &["IsInstanceIncompatibleType"],
        odd_types::is_instance_incompatible_type,
        ANY,
    ),
    (&["Incomparable"], odd_types::incomparable, CREATION),
    (&["IterablePathParameter"], odd_types::iterable_path_parameter, ANY),
    (&["FromTemporalAccessor"], time_from::from_temporal_accessor, CALL),
    (&["InstantTemporalUnit"], time_from::instant_temporal_unit, CALL),
    (&["GuiceAssistedInjectScoping"], guice::assisted_inject_scoping, ANY),
    (
        &["GuiceAssistedParameters"],
        guice::assisted_parameters,
        &["constructor_declaration"],
    ),
    (
        &["GuiceInjectOnFinalField"],
        guice::inject_on_final_field,
        &["field_declaration"],
    ),
    (
        &["InjectMoreThanOneScopeAnnotationOnClass"],
        guice::more_than_one_scope_annotation,
        ANY,
    ),
    (
        &["InjectOnMemberAndConstructor"],
        guice::inject_on_member_and_constructor,
        ANY,
    ),
    (
        &["IncompatibleModifiers"],
        guice::incompatible_modifiers,
        &["annotation", "marker_annotation"],
    ),
    (
        &["RequiredModifiers"],
        guice::required_modifiers,
        &["annotation", "marker_annotation"],
    ),
    (&["RestrictedApi"], restricted::restricted_api, ANY),
    (
        &["CollectionIncompatibleType"],
        collection_types::collection_incompatible_type,
        ANY,
    ),
    (
        &["IncompatibleArgumentType"],
        incompatible_argument::incompatible_argument_type,
        ANY,
    ),
    (&["JUnit4SetUpNotRun"], junit_init::set_up_not_run, METHOD),
    (&["JUnit4TearDownNotRun"], junit_init::tear_down_not_run, METHOD),
    (
        &["JUnit4ClassAnnotationNonStatic"],
        junit_init::class_annotation_non_static,
        METHOD,
    ),
    (
        &["JUnit4TestNotRun"],
        junit_tests::junit4_test_not_run,
        &[
            "AnnotationTypeDeclaration",
            "AnonymousClassDeclaration",
            "ClassDeclaration",
            "EnumDeclaration",
            "ImplicitClassDeclaration",
            "RecordDeclaration",
            "annotation_type_declaration",
            "class_declaration",
            "enum_declaration",
            "interface_declaration",
            "record_declaration",
        ],
    ),
    (&["InfiniteRecursion"], recursion::infinite_recursion, METHOD),
    (&["EqualsWrongThing"], equals_wrong::equals_wrong_thing, METHOD),
    (
        &["JavaxInjectOnAbstractMethod"],
        inject_checks::javax_inject_on_abstract_method,
        METHOD,
    ),
    (
        &["MisplacedScopeAnnotations"],
        inject_checks::misplaced_scope_annotations,
        ANY,
    ),
    (
        &["MissingRuntimeRetention"],
        inject_checks::missing_runtime_retention,
        &["annotation_type_declaration"],
    ),
    (
        &["MoreThanOneInjectableConstructor"],
        inject_checks::more_than_one_injectable_constructor,
        &["annotation", "marker_annotation"],
    ),
    (
        &["MoreThanOneQualifier"],
        inject_checks::more_than_one_qualifier,
        &["annotation", "marker_annotation"],
    ),
    (&["MisusedDayOfYear"], date_format::misused_day_of_year, ANY),
    (&["MisusedWeekYear"], date_format::misused_week_year, ANY),
    (&["JodaToSelf"], date_format::joda_to_self, ANY),
    (
        &["LocalDateTemporalAmount"],
        date_format::local_date_temporal_amount,
        CALL,
    ),
    (&["JUnitAssertSameCheck"], call_defects::junit_assert_same, CALL),
    (&["LossyPrimitiveCompare"], call_defects::lossy_primitive_compare, CALL),
    (&["MathRoundIntLong"], call_defects::math_round_int_long, CALL),
    (
        &["MisleadingEmptyVarargs"],
        call_defects::misleading_empty_varargs,
        CALL,
    ),
    (&["MockitoUsage"], call_defects::mockito_usage, CALL),
    (&["NCopiesOfChar"], call_defects::n_copies_of_char, CALL),
    (&["NonRuntimeAnnotation"], call_defects::non_runtime_annotation, CALL),
    (
        &["ModifyingCollectionWithItself"],
        collection_self::modifying_collection_with_itself,
        CALL,
    ),
    (
        &["LongLiteralLowerCaseSuffix"],
        source_defects::long_literal_lower_case_suffix,
        &[
            "binary_integer_literal",
            "decimal_integer_literal",
            "hex_integer_literal",
            "octal_integer_literal",
        ],
    ),
    (
        &["LoopConditionChecker"],
        source_defects::loop_condition_checker,
        &["for_statement"],
    ),
    (&["NullTernary"], source_defects::null_ternary, &["ternary_expression"]),
    (
        &["NonFinalCompileTimeConstant"],
        source_defects::non_final_compile_time_constant,
        &["constructor_declaration", "method_declaration"],
    ),
    (
        &["NonCanonicalStaticImport"],
        source_defects::non_canonical_static_import,
        &["import_declaration"],
    ),
    (
        &["NullableOnContainingClass"],
        nullable_outer::nullable_on_containing_class,
        ANY,
    ),
    (
        &["NoCanIgnoreReturnValueOnClasses"],
        cirv_classes::no_can_ignore_return_value_on_classes,
        ANY,
    ),
    (&["ArrayEquals"], array_calls::array_equals, CALL),
    (
        &["ArraysAsListPrimitiveArray"],
        array_calls::arrays_as_list_primitive_array,
        CALL,
    ),
    (
        &["CollectionToArraySafeParameter"],
        array_calls::collection_to_array_safe_parameter,
        CALL,
    ),
    (&["BadShiftAmount"], binary_misc::bad_shift_amount, BINARY),
    (
        &["ComparingThisWithNull"],
        binary_misc::comparing_this_with_null,
        BINARY,
    ),
    (&["EqualsNaN"], binary_misc::equals_nan, BINARY),
    (
        &["DiscardedPostfixExpression"],
        binary_misc::discarded_postfix_expression,
        &["update_expression"],
    ),
    (&["DeadThread"], binary_misc::dead_thread, CREATION),
    (&["EqualsReference"], binary_misc::equals_reference, METHOD),
    (
        &["DereferenceWithNullBranch"],
        null_branch::dereference_with_null_branch,
        ANY,
    ),
    (
        &["AsyncFunctionReturnsNull"],
        async_nulls::async_function_returns_null,
        ANY,
    ),
    (
        &["AsyncCallableReturnsNull"],
        async_nulls::async_callable_returns_null,
        ANY,
    ),
    (
        &["DaggerProvidesNull"],
        async_nulls::dagger_provides_null,
        &["return_statement"],
    ),
    (
        &["DangerousLiteralNull"],
        async_nulls::dangerous_literal_null,
        &["null_literal"],
    ),
    (&["DurationFrom"], duration_units::duration_from, CALL),
    (
        &["DurationGetTemporalUnit"],
        duration_units::duration_get_temporal_unit,
        ANY,
    ),
    (&["DurationTemporalUnit"], duration_units::duration_temporal_unit, CALL),
    (
        &["DurationToLongTimeUnit"],
        duration_units::duration_to_long_time_unit,
        CALL,
    ),
    (&["ComparableType"], class_names::comparable_type, ANY),
    (
        &["AutoFactoryAtInject"],
        class_names::auto_factory_at_inject,
        &["annotation", "marker_annotation"],
    ),
    (
        &["ChainingConstructorIgnoresParameter"],
        constructor_chain::chaining_constructor_ignores_parameter,
        &["explicit_constructor_invocation"],
    ),
    (&["DoNotMock"], do_not_mock::do_not_mock, ANY),
    (
        &["CheckNotNullMultipleTimes"],
        constructor_chain::check_not_null_multiple_times,
        &[
            "compact_constructor_declaration",
            "constructor_declaration",
            "method_declaration",
        ],
    ),
    (
        &["AutoValueConstructorOrderChecker"],
        auto_value_order::auto_value_constructor_order,
        CREATION,
    ),
    (
        &["OptionalMapUnusedValue"],
        optional_checks::optional_map_unused_value,
        CALL,
    ),
    (
        &["OptionalOfRedundantMethod"],
        optional_checks::optional_of_redundant_method,
        CALL,
    ),
    (
        &["OverlappingQualifierAndScopeAnnotation"],
        annotation_defects::overlapping_qualifier_and_scope_annotation,
        &["annotation_type_declaration"],
    ),
    (
        &["ParametersButNotParameterized"],
        junit_runners::parameters_but_not_parameterized,
        ANY,
    ),
    (&["PeriodFrom"], period_checks::period_from, CALL),
    (
        &["PeriodGetTemporalUnit"],
        period_checks::period_get_temporal_unit,
        CALL,
    ),
    (
        &["PrivateSecurityContractProtoAccess"],
        proto_checks::private_security_contract_proto_access,
        CALL,
    ),
    (
        &["ProtoStringFieldReferenceEquality"],
        proto_checks::proto_string_field_reference_equality,
        BINARY,
    ),
    (&["ProtocolBufferOrdinal"], proto_checks::protocol_buffer_ordinal, CALL),
    (
        &["ProvidesMethodOutsideOfModule"],
        annotation_defects::provides_method_outside_of_module,
        &["annotation", "marker_annotation"],
    ),
    (&["RandomCast"], random_checks::random_cast, CALL),
    (&["RandomModInteger"], random_checks::random_mod_integer, BINARY),
    (
        &["RecordAccessorInCompactConstructor"],
        misc12::record_accessor_in_compact_constructor,
        CALL,
    ),
    (&["SelfAssertion"], self_assertion::self_assertion, CALL),
    (&["SelfComparison"], self_checks::self_comparison, CALL),
    (&["SelfEquals"], self_checks::self_equals, CALL),
    (&["ShouldHaveEvenArgs"], misc12::should_have_even_args, CALL),
    (
        &["StringBuilderInitWithChar"],
        random_checks::string_builder_init_with_char,
        CREATION,
    ),
    (
        &["SuppressWarningsDeprecated"],
        annotation_defects::suppress_warnings_deprecated,
        &["annotation"],
    ),
    (&["TestExceptionChecker"], junit_runners::test_exception_checker, METHOD),
    (
        &["TestParametersNotInitialized"],
        junit_runners::test_parameters_not_initialized,
        ANY,
    ),
    (&["ThrowNull"], stmt_defects::throw_null, &["throw_statement"]),
    (&["VarTypeName"], stmt_defects::var_type_name, ANY),
    (
        &["UnusedAnonymousClass"],
        stmt_defects::unused_anonymous_class,
        CREATION,
    ),
    (
        &["UnusedCollectionModifiedInPlace"],
        stmt_defects::unused_collection_modified_in_place,
        CALL,
    ),
    (
        &["TheoryButNoTheories"],
        junit_asserts::theory_but_no_theories,
        &[
            "annotation_type_declaration",
            "class_declaration",
            "enum_declaration",
            "interface_declaration",
            "record_declaration",
        ],
    ),
    (
        &["JUnitParameterMethodNotFound"],
        junit_asserts::junit_parameter_method_not_found,
        METHOD,
    ),
    (
        &["TryFailThrowable"],
        junit_asserts::try_fail_throwable,
        &["try_statement", "try_with_resources_statement"],
    ),
    (
        &["UseCorrectAssertInTests"],
        junit_asserts::use_correct_assert_in_tests,
        &[
            "compact_constructor_declaration",
            "constructor_declaration",
            "method_declaration",
        ],
    ),
    (&["ComparisonOutOfRange"], const_checks::comparison_out_of_range, BINARY),
    (&["ConstantOverflow"], const_checks::constant_overflow, BINARY),
    (&["XorPower"], const_checks::xor_power, BINARY),
    (&["DuplicateMapKeys"], call_consts::duplicate_map_keys, CALL),
    (&["InsecureCryptoUsage"], call_consts::insecure_crypto_usage, ANY),
    (&["SubstringOfZero"], call_consts::substring_of_zero, ANY),
    (
        &["ThreadBuilderNameWithPlaceholder"],
        call_consts::thread_builder_name_with_placeholder,
        ANY,
    ),
    (&["FloggerLogVarargs"], call_consts::flogger_log_varargs, ANY),
    (&["ZoneIdOfZ"], call_consts::zone_id_of_z, CALL),
    (
        &["LenientFormatStringValidation"],
        call_consts::lenient_format_string_validation,
        CALL,
    ),
    (&["ExtendsAutoValue"], auto_value::extends_auto_value, ANY),
    (&["InvalidTimeZoneID"], time_constants::invalid_time_zone_id, CALL),
    (&["InvalidZoneId"], time_constants::invalid_zone_id, CALL),
    (
        &["InvalidJavaTimeConstant"],
        time_constants::invalid_java_time_constant,
        CALL,
    ),
    (&["AlwaysThrows"], always_throws::always_throws, ANY),
    (
        &["StaticMockMember"],
        fix_compiles::static_mock_member,
        &["constant_declaration", "field_declaration"],
    ),
    (
        &["MissingFail"],
        missing_fail::missing_fail,
        &[
            "compact_constructor_declaration",
            "constructor_declaration",
            "method_declaration",
        ],
    ),
    (&["TryFailRefactoring"], assert_throws_fix::try_fail_refactoring, ANY),
    (
        &["AssertThrowsMinimizer"],
        assert_throws_minimizer::assert_throws_minimizer,
        &[
            "compact_constructor_declaration",
            "constructor_declaration",
            "method_declaration",
        ],
    ),
    (&["TruthAssertExpected"], truth_expected::truth_assert_expected, ANY),
    (
        &["MutableGuiceModule"],
        fix_compiles::mutable_guice_module,
        &["field_declaration"],
    ),
    (&["NewFileSystem"], always_throws::new_file_system, ANY),
    (&["StringJoin"], size_join::string_join, CALL),
    (
        &["SizeGreaterThanOrEqualsZero"],
        size_join::size_greater_than_or_equals_zero,
        BINARY,
    ),
    (
        &["ThrowIfUncheckedKnownChecked"],
        size_join::throw_if_unchecked_known_checked,
        CALL,
    ),
    (
        &["PreconditionsInvalidPlaceholder"],
        size_join::preconditions_invalid_placeholder,
        CALL,
    ),
    (
        &["NullNeedsCastForVarargs"],
        null_varargs::null_needs_cast_for_varargs,
        CALL,
    ),
    (&["LockOnBoxedPrimitive"], boxed_lock::lock_on_boxed_primitive, ANY),
    (
        &["ProtoTruthMixedDescriptors"],
        proto_builders::proto_truth_mixed_descriptors,
        CALL,
    ),
    (&["SetUnrecognized"], proto_builders::set_unrecognized, CALL),
    (&["RedundantSetterCall"], proto_builders::redundant_setter_call, CALL),
    (
        &["ProtoBuilderReturnValueIgnored"],
        proto_build_ignored::proto_builder_return_value_ignored,
        ANY,
    ),
    (
        &["OverridesJavaxInjectableMethod"],
        inject_codegen::overrides_javax_injectable_method,
        METHOD,
    ),
    (
        &["RefersToDaggerCodegen"],
        inject_codegen::refers_to_dagger_codegen,
        CALL,
    ),
    (&["MisleadingEscapedSpace"], source_text::misleading_escaped_space, ANY),
    (
        &["CompatibleWithAnnotationMisuse"],
        annotation_misuse::compatible_with_misuse,
        &["annotation"],
    ),
    (&["JavaDurationWithNanos"], time_with::java_duration_with_nanos, CALL),
    (
        &["JavaDurationWithSeconds"],
        time_with::java_duration_with_seconds,
        CALL,
    ),
    (&["JodaDurationWithMillis"], time_with::joda_duration_with_millis, CALL),
    (
        &["JavaInstantGetSecondsGetNano"],
        time_with::java_instant_get_seconds_get_nano,
        CALL,
    ),
    (
        &["JavaLocalDateTimeGetNano"],
        time_with::java_local_date_time_get_nano,
        CALL,
    ),
    (&["JavaLocalTimeGetNano"], time_with::java_local_time_get_nano, CALL),
    (&["JavaPeriodGetDays"], time_with::java_period_get_days, CALL),
    (&["JodaConstructors"], time_with::joda_constructors, CREATION),
    (&["JodaDateTimeConstants"], time_with::joda_date_time_constants, ANY),
    (
        &["JavaxInjectOnFinalField"],
        inject_more::javax_inject_on_final_field,
        &["annotation", "marker_annotation"],
    ),
    (
        &["InjectOnConstructorOfAbstractClass"],
        inject_more::inject_on_constructor_of_abstract_class,
        &["constructor_declaration"],
    ),
    (
        &["InjectedConstructorAnnotations"],
        inject_more::injected_constructor_annotations,
        &["constructor_declaration"],
    ),
    (
        &["InjectScopeAnnotationOnInterfaceOrAbstractClass"],
        inject_more::scope_annotation_on_interface_or_abstract_class,
        &["annotation", "marker_annotation"],
    ),
    (
        &["InjectInvalidTargetingOnScopingAnnotation"],
        inject_more::invalid_targeting_on_scoping_annotation,
        &["annotation_type_declaration"],
    ),
    (
        &["JUnit3FloatingPointComparisonWithoutDelta"],
        junit_more::junit3_floating_point_comparison_without_delta,
        CALL,
    ),
    (
        &["JUnit4ClassUsedInJUnit3"],
        junit_more::junit4_class_used_in_junit3,
        ANY,
    ),
    (
        &["JUnitAmbiguousTestClass"],
        junit_more::junit_ambiguous_test_class,
        ANY,
    ),
    (&["JUnitIncompatibleType"], junit_more::junit_incompatible_type, CALL),
    (
        &["HardCodedSdCardPath"],
        misc_defect_shapes::hard_coded_sd_card_path,
        &["binary_expression", "string_literal"],
    ),
    (
        &["ICCProfileGetInstance"],
        misc_defect_shapes::icc_profile_get_instance,
        CALL,
    ),
    (
        &["IncorrectMainMethod"],
        misc_defect_shapes::incorrect_main_method,
        METHOD,
    ),
    (
        &["IncrementInForLoopAndHeader"],
        misc_defect_shapes::increment_in_for_loop_and_header,
        &["for_statement"],
    ),
    (
        &["InstanceOfAndCastMatchWrongType"],
        misc_defect_shapes::instance_of_and_cast_match_wrong_type,
        &["cast_expression"],
    ),
    (&["IntFloatConversion"], misc_defect_shapes::int_float_conversion, CALL),
    (
        &["InconsistentHashCode"],
        hash_code_checks::inconsistent_hash_code,
        &["class_declaration", "enum_declaration", "record_declaration"],
    ),
    (&["JodaInstantWithMillis"], joda_checks::joda_instant_with_millis, CALL),
    (&["JodaNewPeriod"], joda_checks::joda_new_period, CALL),
    (&["JodaPlusMinusLong"], joda_checks::joda_plus_minus_long, CALL),
    (
        &["JodaTimeConverterManager"],
        joda_checks::joda_time_converter_manager,
        CALL,
    ),
    (&["LongFloatConversion"], numeric_calls::long_float_conversion, ANY),
    (&["MathAbsoluteNegative"], numeric_calls::math_absolute_negative, CALL),
    (
        &["MultipleUnaryOperatorsInMethodCall"],
        numeric_calls::multiple_unary_operators_in_method_call,
        ANY,
    ),
    (
        &["NegativeCharLiteral"],
        numeric_calls::negative_char_literal,
        &["cast_expression"],
    ),
    (
        &["LockOnNonEnclosingClassLiteral"],
        contextual_misc::lock_on_non_enclosing_class_literal,
        &["synchronized_statement"],
    ),
    (
        &["MissingRefasterAnnotation"],
        contextual_misc::missing_refaster_annotation,
        ANY,
    ),
    (&["MultimapKeys"], contextual_misc::multimap_keys, CALL),
    (
        &["MultipleParallelOrSequentialCalls"],
        contextual_misc::multiple_parallel_or_sequential_calls,
        CALL,
    ),
    (
        &["NamedLikeContextualKeyword"],
        contextual_misc::named_like_contextual_keyword,
        ANY,
    ),
    (&["LiteEnumValueOf"], contextual_misc::lite_enum_value_of, CALL),
    (
        &["BadInstanceof"],
        bad_instanceof::bad_instanceof,
        &["instanceof_expression"],
    ),
    (
        &["NestedInstanceOfConditions"],
        nested_instanceof::nested_instance_of_conditions,
        &["if_statement"],
    ),
    (
        &["NonCanonicalStaticMemberImport"],
        nested_instanceof::non_canonical_static_member_import,
        &["import_declaration"],
    ),
    (&["NullOptional"], optional_nulls::null_optional, ANY),
    (&["NullableOptional"], optional_nulls::nullable_optional, ANY),
    (
        &["NullableConstructor"],
        optional_nulls::nullable_constructor,
        &["constructor_declaration"],
    ),
    (
        &["OptionalMapToOptional"],
        optional_nulls::optional_map_to_optional,
        CALL,
    ),
    (&["MockIllegalThrows"], mockito_setup::mock_illegal_throws, CALL),
    (&["MockitoDoSetup"], mockito_setup::mockito_do_setup, CALL),
    (&["CacheLoaderNull"], async_nulls::cache_loader_null, ANY),
    (&["DoNotMockAutoValue"], do_not_mock::do_not_mock_auto_value, ANY),
    (
        &["BareDotMetacharacter"],
        misc_defect_calls::bare_dot_metacharacter,
        CALL,
    ),
    (
        &["InvalidPatternSyntax"],
        misc_defect_calls::invalid_pattern_syntax,
        CALL,
    ),
    (
        &["TemporalAccessorGetChronoField"],
        temporal_fields::temporal_accessor_get_chrono_field,
        CALL,
    ),
    (&["SunApi"], sun_api::sun_api, ANY),
    (&["ASTHelpersSuggestions"], ast_helpers::ast_helpers_suggestions, CALL),
    (
        &["RecordComponentAccessorAnnotationConflict"],
        record_components::record_component_accessor_annotation_conflict,
        &["record_declaration"],
    ),
    (
        &["ModifySourceCollectionInStream"],
        modify_source::modify_source_collection_in_stream,
        ANY,
    ),
    (&["TypeNameShadowing"], type_shadowing::type_name_shadowing, ANY),
    (&["UseBinds"], use_binds::use_binds, METHOD),
    (
        &["InlineMeValidator"],
        inline_me::inline_me_validator,
        &[
            "annotation_type_element_declaration",
            "compact_constructor_declaration",
            "constructor_declaration",
            "method_declaration",
        ],
    ),
    (
        &["CharacterGetNumericValue"],
        misc_defect_calls::character_get_numeric_value,
        CALL,
    ),
    (&["GetClassOnEnum"], misc_defect_calls::get_class_on_enum, CALL),
    (&["BigDecimalEquals"], misc_defect_calls::big_decimal_equals, CALL),
    (
        &["CollectorShouldNotUseState"],
        misc_defect_calls::collector_should_not_use_state,
        CALL,
    ),
    (
        &["BindingToUnqualifiedCommonType"],
        misc_defect_calls::binding_to_unqualified_common_type,
        ANY,
    ),
    (&["DeprecatedVariable"], declaration_defects::deprecated_variable, ANY),
    (
        &["AutoValueFinalMethods"],
        auto_value_fields::auto_value_final_methods,
        &[
            "class_declaration",
            "enum_declaration",
            "interface_declaration",
            "record_declaration",
        ],
    ),
    (
        &["AssertSameIncompatible"],
        assert_order::assert_same_incompatible,
        CALL,
    ),
    (
        &["BoxedPrimitiveConstructor"],
        boxed_constructor::boxed_primitive_constructor,
        CREATION,
    ),
    (
        &["CatchFail"],
        catch_fail::catch_fail,
        &["try_statement", "try_with_resources_statement"],
    ),
    (
        &["AssertEqualsArgumentOrderChecker"],
        assert_order::assert_equals_argument_order,
        CALL,
    ),
    (
        &["FloggerPerWithoutRateLimit"],
        flogger_calls::flogger_per_without_rate_limit,
        ANY,
    ),
    (
        &["FloggerLogWithCause"],
        flogger_calls::flogger_log_with_cause,
        &["catch_clause"],
    ),
    (
        &["FloggerRedundantIsEnabled"],
        flogger_calls::flogger_redundant_is_enabled,
        &["if_statement"],
    ),
    (
        &["AutoValueImmutableFields"],
        auto_value_fields::auto_value_immutable_fields,
        &[
            "class_declaration",
            "enum_declaration",
            "interface_declaration",
            "record_declaration",
        ],
    ),
    (
        &["ClosingStandardOutputStreams"],
        declaration_defects::closing_standard_output_streams,
        &["try_with_resources_statement"],
    ),
    (
        &["AssistedInjectAndInjectOnConstructors"],
        declaration_defects::assisted_inject_and_inject_on_constructors,
        &["class_declaration", "enum_declaration", "record_declaration"],
    ),
    (
        &["AssistedInjectAndInjectOnSameConstructor"],
        declaration_defects::assisted_inject_and_inject_on_same_constructor,
        &["annotation", "marker_annotation"],
    ),
    (
        &["AttemptedNegativeZero"],
        constant_exprs::attempted_negative_zero,
        &["unary_expression"],
    ),
    (
        &["ErroneousBitwiseExpression"],
        constant_exprs::erroneous_bitwise_expression,
        BINARY,
    ),
    (
        &["ComplexBooleanConstant"],
        constant_exprs::complex_boolean_constant,
        BINARY,
    ),
    (
        &["NarrowingCompoundAssignment"],
        constant_exprs::narrowing_compound_assignment,
        &["assignment_expression"],
    ),
    (
        &["UnnecessaryBreakInSwitch"],
        labels::unnecessary_break_in_switch,
        &["switch_rule"],
    ),
    (&["AddressSelection"], jdk_calls::address_selection, ANY),
    (&["ScannerUseDelimiter"], jdk_calls::scanner_use_delimiter, ANY),
    (
        &["ErroneousThreadPoolConstructorChecker"],
        jdk_calls::erroneous_thread_pool_constructor,
        CREATION,
    ),
    (&["DateChecker"], jdk_calls::date_checker, ANY),
    (
        &["DuplicateDateFormatField"],
        date_format::duplicate_date_format_field,
        ANY,
    ),
    (&["FloggerMessageFormat"], flogger_format::flogger_message_format, CALL),
    (
        &["FloggerStringConcatenation"],
        flogger_format::flogger_string_concatenation,
        CALL,
    ),
    (&["OutlineNone"], outline_none::outline_none, ANY),
    (&["CanonicalDuration"], duration_calls::canonical_duration, CALL),
    (
        &["JodaWithDurationAddedLong"],
        duration_calls::joda_with_duration_added_long,
        CALL,
    ),
    (
        &["BigDecimalLiteralDouble"],
        big_decimal::big_decimal_literal_double,
        CREATION,
    ),
    (
        &["UnnecessarilyVisible"],
        framework_methods::unnecessarily_visible,
        &["constructor_declaration", "method_declaration"],
    ),
    (
        &["DoNotClaimAnnotations"],
        framework_methods::do_not_claim_annotations,
        METHOD,
    ),
    (&["UnsafeFinalization"], framework_methods::unsafe_finalization, CALL),
    (
        &["TraditionalSwitchExpression"],
        declaration_warnings::traditional_switch_expression,
        &["switch_block_statement_group"],
    ),
    (
        &["TransientMisuse"],
        declaration_warnings::transient_misuse,
        &["field_declaration"],
    ),
    (
        &["RecordComponentOverride"],
        declaration_warnings::record_component_override,
        &["record_declaration"],
    ),
    (
        &["ToStringReturnsNull"],
        declaration_warnings::to_string_returns_null,
        METHOD,
    ),
    (
        &["SwigMemoryLeak"],
        declaration_warnings::swig_memory_leak,
        &["string_literal"],
    ),
    (&["SystemConsoleNull"], declaration_warnings::system_console_null, CALL),
    (
        &["PreconditionsCheckNotNullRepeated"],
        call_arguments::preconditions_check_not_null_repeated,
        CALL,
    ),
    (
        &["PrimitiveArrayPassedToVarargsMethod"],
        call_arguments::primitive_array_passed_to_varargs_method,
        CALL,
    ),
    (
        &["PrimitiveAtomicReference"],
        call_arguments::primitive_atomic_reference,
        CALL,
    ),
    (
        &["ProtoDurationGetSecondsGetNano"],
        call_arguments::proto_duration_get_seconds_get_nano,
        CALL,
    ),
    (
        &["ProtoTimestampGetSecondsGetNano"],
        call_arguments::proto_timestamp_get_seconds_get_nano,
        CALL,
    ),
    (
        &["RethrowReflectiveOperationExceptionAsLinkageError"],
        self_and_stream_calls::rethrow_reflective_operation_exception,
        &["throw_statement"],
    ),
    (
        &["SuperCallToObjectMethod"],
        self_and_stream_calls::super_call_to_object_method,
        CALL,
    ),
    (&["StreamToIterable"], self_and_stream_calls::stream_to_iterable, ANY),
    (
        &["SelfAlwaysReturnsThis"],
        self_and_stream_calls::self_always_returns_this,
        METHOD,
    ),
    (
        &["QualifierOrScopeOnInjectMethod"],
        inject_method_annotations::qualifier_or_scope_on_inject_method,
        &[
            "compact_constructor_declaration",
            "constructor_declaration",
            "method_declaration",
        ],
    ),
    (
        &["QualifierWithTypeUse"],
        inject_method_annotations::qualifier_with_type_use,
        &["annotation_type_declaration"],
    ),
    (
        &["PreferInstanceofOverGetKind"],
        tree_kind_checks::prefer_instanceof_over_get_kind,
        ANY,
    ),
    (
        &["TruthContainsExactlyElementsInUsage"],
        truth_exactly::truth_contains_exactly_elements_in_usage,
        CALL,
    ),
    (&["PreferTestParameter"], test_parameter::prefer_test_parameter, METHOD),
    (
        &["RobolectricShadowDirectlyOn"],
        robolectric_shadow::robolectric_shadow_directly_on,
        CALL,
    ),
    (
        &["MissingImplementsComparable"],
        class_declaration_checks::missing_implements_comparable,
        METHOD,
    ),
    (
        &["IterableAndIterator"],
        class_declaration_checks::iterable_and_iterator,
        &[
            "class_declaration",
            "enum_declaration",
            "interface_declaration",
            "record_declaration",
        ],
    ),
    (&["Overrides"], class_declaration_checks::overrides, ANY),
    (
        &["InjectOnBugCheckers"],
        class_declaration_checks::inject_on_bug_checkers,
        &["constructor_declaration"],
    ),
    (
        &["OverridesGuiceInjectableMethod"],
        class_declaration_checks::overrides_guice_injectable_method,
        METHOD,
    ),
    (
        &["OverridingMethodInconsistentArgumentNamesChecker"],
        class_declaration_checks::overriding_method_inconsistent_argument_names,
        METHOD,
    ),
    (&["JUnitMethodInvoked"], method_call_checks::junit_method_invoked, CALL),
    (
        &["ThrowIfUncheckedKnownUnchecked"],
        method_call_checks::throw_if_unchecked_known_unchecked,
        CALL,
    ),
    (&["GuiceNestedCombine"], method_call_checks::guice_nested_combine, CALL),
    (&["TypeEquals"], method_call_checks::type_equals, ANY),
    (&["ThreadJoinLoop"], thread_time_checks::thread_join_loop, CALL),
    (&["FloggerWithoutCause"], flogger_causes::flogger_without_cause, ANY),
    (&["FloggerWithCause"], flogger_causes::flogger_with_cause, ANY),
    (
        &["FutureTransformAsync"],
        future_transform::future_transform_async,
        CALL,
    ),
    (
        &["FragmentNotInstantiable"],
        android_fragments::fragment_not_instantiable,
        ANY,
    ),
    (&["FragmentInjection"], android_fragments::fragment_injection, ANY),
    (
        &["UnnecessaryMethodInvocationMatcher"],
        matcher_wrapping::unnecessary_method_invocation_matcher,
        CALL,
    ),
    (
        &["TimeInStaticInitializer"],
        thread_time_checks::time_in_static_initializer,
        ANY,
    ),
    (
        &["ExtendingJUnitAssert"],
        junit_cleanups::extending_junit_assert,
        &["class_declaration"],
    ),
    (&["JUnit4EmptyMethods"], junit_cleanups::junit4_empty_methods, METHOD),
    (
        &["AssertThrowsBlockToExpression"],
        junit_cleanups::assert_throws_block_to_expression,
        CALL,
    ),
    (
        &["ScopeOnModule"],
        dagger_modules::scope_on_module,
        &[
            "annotation_type_declaration",
            "class_declaration",
            "enum_declaration",
            "interface_declaration",
            "record_declaration",
        ],
    ),
    (
        &["PrivateConstructorForNoninstantiableModule"],
        dagger_modules::private_constructor_for_noninstantiable_module,
        &["class_declaration"],
    ),
    (&["ListRemoveAmbiguous"], list_remove::list_remove_ambiguous, CALL),
    (
        &["UnnecessarySetDefault"],
        null_pointer_tester::unnecessary_set_default,
        ANY,
    ),
    (
        &["StaticGuardedByInstance"],
        guarded_writes::static_guarded_by_instance,
        &["synchronized_statement"],
    ),
    (&["SelfSet"], constant_expression_checks::self_set, CALL),
    (
        &["TruthConstantAsserts"],
        constant_expression_checks::truth_constant_asserts,
        CALL,
    ),
    (
        &["DuplicateAssertion"],
        constant_expression_checks::duplicate_assertion,
        &["block", "constructor_body"],
    ),
    (&["IgnoredPureGetter"], ignored_values::ignored_pure_getter, ANY),
    (&["RxReturnValueIgnored"], ignored_values::rx_return_value_ignored, CALL),
    (
        &["UnnecessaryAssignment"],
        framework_assignments::unnecessary_assignment_expression,
        &["assignment_expression"],
    ),
    (
        &["UnnecessaryAssignment"],
        framework_assignments::unnecessary_assignment_variable,
        &[
            "constant_declaration",
            "enum_constant",
            "field_declaration",
            "formal_parameter",
            "local_variable_declaration",
        ],
    ),
    (
        &["ImmutableSetForContains"],
        immutable_set_contains::immutable_set_for_contains,
        &["class_declaration", "enum_declaration", "record_declaration"],
    ),
    (&["CloseableProvides"], provides_checks::closeable_provides, METHOD),
    (
        &["EmptySetMultibindingContributions"],
        provides_checks::empty_set_multibinding_contributions,
        METHOD,
    ),
    (
        &["ComparableAndComparator"],
        comparable_checks::comparable_and_comparator,
        &[
            "annotation_type_declaration",
            "class_declaration",
            "enum_declaration",
            "interface_declaration",
            "local_class_declaration",
            "org.junit.jupiter.api.Nested",
            "record_declaration",
        ],
    ),
    (
        &["BadComparable"],
        comparable_checks::bad_comparable,
        &["cast_expression"],
    ),
    (
        &["DateFormatConstant"],
        date_format_constant::date_format_constant,
        &["variable_declarator"],
    ),
    (
        &["ExpensiveLenientFormatString"],
        format_checks::expensive_lenient_format_string,
        CALL,
    ),
    (
        &["FormatStringShouldUsePlaceholders"],
        format_checks::format_string_should_use_placeholders,
        CALL,
    ),
    (&["FormatString"], format_string::format_string, ANY),
    (&["FloggerFormatString"], format_string::flogger_format_string, ANY),
    (
        &["OrphanedFormatString"],
        format_string::orphaned_format_string,
        &["binary_expression", "string_literal"],
    ),
    (
        &["FormatStringAnnotation"],
        format_annotation::format_string_annotation,
        ANY,
    ),
    (
        &["FloatingPointAssertionWithinEpsilon"],
        float_epsilon::floating_point_assertion_within_epsilon,
        CALL,
    ),
    (&["TruthGetOrDefault"], truth_checks::truth_get_or_default, CALL),
    (
        &["BugPatternNaming"],
        bug_pattern_naming::bug_pattern_naming,
        &["class_declaration"],
    ),
    (
        &["ExpectedExceptionChecker"],
        expected_exception::expected_exception_checker,
        &[
            "compact_constructor_declaration",
            "constructor_declaration",
            "method_declaration",
        ],
    ),
    (
        &["AutoValueSubclassLeaked"],
        auto_value_leaks::auto_value_subclass_leaked,
        ANY,
    ),
    (
        &["ChainedAssertionLosesContext"],
        truth_chaining::chained_assertion_loses_context,
        CALL,
    ),
    (
        &["AssertionFailureIgnored"],
        assertion_failures::assertion_failure_ignored,
        CALL,
    ),
    (
        &["AssertThrowsMultipleStatements"],
        assert_throws::assert_throws_multiple_statements,
        CALL,
    ),
    (
        &["ThreeLetterTimeZoneID"],
        three_letter_zones::three_letter_time_zone_id,
        CALL,
    ),
    (
        &["WakelockReleasedDangerously"],
        wakelock::wakelock_released_dangerously,
        CALL,
    ),
    (&["IsLoggableTagLength"], is_loggable::is_loggable_tag_length, CALL),
    (
        &["BinderIdentityRestoredDangerously"],
        binder_identity::binder_identity_restored_dangerously,
        CALL,
    ),
    (
        &["ParcelableCreator"],
        parcelable_creator::parcelable_creator,
        &["class_declaration", "enum_declaration", "record_declaration"],
    ),
    (
        &["RectIntersectReturnValueIgnored"],
        rect_intersect::rect_intersect_return_value_ignored,
        ANY,
    ),
    (
        &["AutoValueBoxedValues"],
        auto_value_boxed::auto_value_boxed_values,
        &[
            "annotation_type_declaration",
            "class_body",
            "class_declaration",
            "enum_declaration",
            "interface_declaration",
            "record_declaration",
        ],
    ),
    (
        &["MislabeledAndroidString"],
        android_strings::mislabeled_android_string,
        &["field_access"],
    ),
    (
        &["BundleDeserializationCast"],
        bundle_cast::bundle_deserialization_cast,
        &["cast_expression"],
    ),
    (
        &["MisformattedTestData"],
        misformatted_test_data::misformatted_test_data,
        CALL,
    ),
    (
        &["FloggerArgumentToString"],
        flogger_args::flogger_argument_to_string,
        CALL,
    ),
];

/// Checks that look at a whole file. They run after the walk: a call they work out ahead of the checks above would
/// leave the resolver with answers found in a different order.
const FILE_CHECKS: &[(&[&str], Check)] = &[
    (
        &["FloggerRequiredModifiers"],
        flogger_modifiers::flogger_required_modifiers,
    ),
    (&["DeeplyNested"], deep::deeply_nested),
    (&["InlineMeInliner"], inliner::inline_me_inliner),
    (
        &["StronglyTypeByteString"],
        strong_byte_string::strongly_type_byte_string,
    ),
    (&["UnnecessaryBoxedVariable"], boxed::unnecessary_boxed_variable),
    (&["UnusedMethod"], unused_methods::unused_method),
    (&["NotJavadoc"], docplaced::not_javadoc),
    (&["AlmostJavadoc"], docplaced::almost_javadoc),
    (&["InlineTrivialConstant"], constants::inline_trivial_constant),
    (&["StronglyTypeTime"], strong_time::strongly_type_time),
    (&["UnicodeEscape"], lexical::unicode_escape),
    (&["MultipleTopLevelClasses"], lexical::multiple_top_level_classes),
    (&["DeduplicateConstants"], dedupe::deduplicate_constants),
    (&["FieldCanBeLocal"], fieldlocal::field_can_be_local),
    (&["UnusedNestedClass"], unused_nested::unused_nested_class),
    (&["AlreadyChecked"], already_checked::already_checked),
    (
        &["JUnit4TestsNotRunWithinEnclosed"],
        junit_tests::junit4_tests_not_run_within_enclosed,
    ),
    (&["ClassName"], class_names::class_name),
    (&["PackageInfo"], misc12::package_info),
    (
        &["UnicodeDirectionalityCharacters"],
        stmt_defects::unicode_directionality_characters,
    ),
    (&["UnicodeInCode"], source_text::unicode_in_code),
    (&["TreeToString"], tree_to_string::tree_to_string),
    (&["MockNotUsedInProduction"], mock_unused::mock_not_used_in_production),
    (&["DefaultPackage"], declaration_defects::default_package),
    (
        &["EmptyTopLevelDeclaration"],
        declaration_defects::empty_top_level_declaration,
    ),
    (&["DirectInvocationOnMock"], mock_invocations::direct_invocation_on_mock),
    (&["UnusedLabel"], labels::unused_label),
    (
        &["UnnecessaryTestMethodPrefix"],
        framework_methods::unnecessary_test_method_prefix,
    ),
    (
        &["MemoizeConstantVisitorStateLookups"],
        visitor_state::memoize_constant_visitor_state_lookups,
    ),
    (&["RuleNotRun"], rule_not_run::rule_not_run),
    (&["UnnecessaryCopy"], unnecessary_copy::unnecessary_copy),
    (&["PackageLocation"], package_location::package_location),
    (
        &["OptionalNotPresent"],
        constant_expression_checks::optional_not_present,
    ),
    (&["NoAllocation"], no_allocation::no_allocation),
    (&["MustBeClosedChecker", "MustBeClosed"], must_be_closed::must_be_closed),
    (&["GuardedBy"], guarded_by::guarded_by),
    (&["RedundantNullCheck"], redundant_null_check::redundant_null_check),
    (&["UnsafeWildcard"], unsafe_wildcard::unsafe_wildcard),
    (&["NullArgumentForNonNullParameter"], null_argument::null_argument),
    (&["ReferenceEquality"], operators::reference_equality_file),
];

/// Checks Error Prone runs only on code that is not test-only (`isTestOnlyTarget()` makes them return early).
const NOT_ON_TEST_ONLY: &[&str] = &[
    "BanClassLoader",
    "BanJNDI",
    "BanSerializableRead",
    "CheckedExceptionNotThrown",
    "ConstantPatternCompile",
    "DefaultPackage",
    "ExposedPrivateType",
    "Interruption",
    "LiteProtoToString",
    "MissingSummary",
    "StaticAssignmentOfThrowable",
    "ThrowSpecificExceptions",
    "TimeInStaticInitializer",
];

/// Checks Error Prone runs only when the project turns them on (they are silent at their default suggestion level):
/// the engine runs them only when `--errorprone-only` or `--rules` names them.
const ONLY_WHEN_SELECTED: &[&str] = &["JSpecifyUnrecognizedAnnotationLocation", "RequireExplicitNullMarking"];

/// Other names a check answers to in `@SuppressWarnings` (`altNames`), for the checks ported with theirs.
const ALT_NAMES: &[(&str, &str)] = &[
    ("MissingFail", "missing-fail"),
    ("FallThrough", "fallthrough"),
    ("Finally", "finally"),
    ("StaticQualifiedUsingExpression", "static"),
    ("CheckReturnValue", "ResultOfMethodCallIgnored"),
    ("CheckReturnValue", "ReturnValueIgnored"),
    ("ReturnValueIgnored", "ResultOfMethodCallIgnored"),
    ("ReturnValueIgnored", "CheckReturnValue"),
];

pub struct ErrorProne;

/// The row that lists, for each file the engine read, the checks of `--errorprone-may-report` that may report there.
const MAY_REPORT: &str = "_MayReport";
/// The row for a class an annotation processor changed (`--errorprone-audit-classes`): the class file the build wrote for it
/// has members its source does not explain.
/// The row that lists, for a file, the engine's checks it leaves to Error Prone there.
const HAND_BACK: &str = "_HandBack";
/// The row for a place where Lombok rewrites written code in a way the engine does not model (`lombok_rewrites`):
/// Error Prone has to check that file.
const LOMBOK_REWRITE: &str = "_LombokRewrite";
/// The row that lists, for a file, the checks Error Prone crashes on there (`lombok_crashes`).
const CRASH: &str = "_Crash";
/// Checks whose findings nitpicker drops inside classes with certain annotations; their rows carry the annotations.
const CLASS_EXEMPTED: &[&str] = &["IdentifierName", "PrivateConstructorForUtilityClass"];
const CLASS_KINDS: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "annotation_type_declaration",
];

/// javac analyzes a `package-info.java` that declares types as two units, so Error Prone reports each finding there twice.
fn twice_analyzed(file: &SourceFile) -> bool {
    file.path.replace('\\', "/").rsplit('/').next() == Some("package-info.java")
        && crate::engine::source::children(file.tree.root_node())
            .into_iter()
            .any(|part| CLASS_KINDS.contains(&part.kind()))
}

/// The copy javac's second analysis of a `package-info.java` reports: ReturnValueIgnored no longer offers the
/// `var unused = ...` fix there, only removing the line.
fn second_pass(mut finding: Finding) -> Finding {
    if finding.rule != "ReturnValueIgnored" {
        return finding;
    }
    let Some(start) = finding.message.find("'var unused") else {
        return finding;
    };
    let Some(end) = finding.message[start..]
        .find("' or ")
        .map(|at| start + at + "' or ".len())
    else {
        return finding;
    };
    finding.message.replace_range(start..end, "");
    finding
}

impl FileRule for ErrorProne {
    fn id(&self) -> &'static str {
        "_ErrorProne"
    }
    fn needs_project(&self) -> bool {
        true
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    fn finish(&self, _project: &Project, _out: &mut Vec<Finding>) {
        if let Some(table) = profile::take() {
            eprint!("{table}");
        }
    }
    fn check_in(&self, file: &SourceFile, project: &Project, out: &mut Vec<Finding>) {
        let Some(project) = project.downcast_ref::<JavaProject>() else {
            return;
        };
        let selected = crate::java::selection::of(&project.request, "_ErrorProne");
        Self::check_selected(file, project, selected.as_deref(), out);
    }
}

impl ErrorProne {
    fn check_selected(file: &SourceFile, project: &JavaProject, selected: Option<&[String]>, out: &mut Vec<Finding>) {
        Self::check_timed(
            file,
            project,
            selected,
            out,
            crate::engine::settings::debugging("errorprone-profile"),
        );
    }

    /// `profiling` times every check on every node and adds it to the run's table, printed by `finish`.
    fn check_timed(
        file: &SourceFile,
        project: &JavaProject,
        selected: Option<&[String]>,
        out: &mut Vec<Finding>,
        profiling: bool,
    ) {
        if under_any(&file.path, &project.request.paths("--errorprone-context-roots")) {
            return;
        }
        let scope = &FileScope::of(file);
        let audited = project.request.paths("--errorprone-audit-classes");
        if !audited.is_empty() {
            out.extend(processor_audit::rewritten_findings(
                file,
                scope,
                &audited,
                &project.index,
            ));
        }
        let resolver = &Resolver::exact(&project.index, file, scope);
        let _parents = ParentTable::of(file.tree.root_node());
        let context = Context::of(resolver, project, file, selected);
        let plan = plan::of(context.selected, context.test_only());
        let (checks, dispatch) = (&plan.checks, &plan.dispatch);
        let mut spent = vec![0u128; checks.len()];
        walk(file.tree.root_node(), |node| {
            if node.is_named() {
                for &at in dispatch.checks(node) {
                    let check = checks[at].1;
                    if profiling {
                        let started = std::time::Instant::now();
                        check(&context, node);
                        spent[at] += started.elapsed().as_nanos();
                    } else {
                        check(&context, node);
                    }
                }
            }
        });
        flow_nullness::dump(&context, file.tree.root_node());
        let mut file_spent = Vec::new();
        for (names, check) in &plan.file_checks {
            let started = std::time::Instant::now();
            check(&context, file.tree.root_node());
            if profiling {
                file_spent.push((names[0], started.elapsed().as_nanos()));
            }
        }
        if profiling {
            profile::add(checks.iter().map(|(names, ..)| names[0]).zip(spent).chain(file_spent));
        }
        let rewrites = if project.index.lombok {
            lombok_rewrites::rewrites(&context, file.tree.root_node())
        } else {
            Vec::new()
        };
        let moved = if project.index.lombok {
            lombok_rewrites::moved_initializers(&context, file.tree.root_node())
        } else {
            Vec::new()
        };
        let moved: Vec<((usize, usize), (usize, usize))> = moved
            .into_iter()
            .map(|(from, to)| (context.line_column(from), context.line_column(to)))
            .collect();
        let places: Vec<(usize, usize)> = rewrites.iter().map(|rewrite| context.line_column(rewrite.at)).collect();
        let may_report_answer = project.request.text("--errorprone-may-report").map(|asked| {
            let asked: Vec<&str> = asked.split(',').filter(|name| !name.is_empty()).collect();
            may_report::may_report(&asked, &context)
        });
        let handed = context.handed.take();
        let crashed = lombok_crashes::crashes(&context, file.tree.root_node());
        let mut found = context.out.into_inner();
        found.retain(|finding| {
            !moved
                .iter()
                .any(|(from, to)| (finding.line, finding.column) >= *from && (finding.line, finding.column) < *to)
        });
        for (rewrite, (line, column)) in rewrites.into_iter().zip(places) {
            found.push(Finding {
                file: file.path.clone(),
                line,
                column,
                rule: LOMBOK_REWRITE.to_string(),
                message: rewrite.feature.to_string(),
                symbol: None,
                priority: None,
                arguments: None,
                end: None,
            });
        }
        if twice_analyzed(file) {
            found = found
                .into_iter()
                .flat_map(|finding| {
                    let second = second_pass(finding.clone());
                    [finding, second]
                })
                .collect();
        }
        out.append(&mut found);
        if !handed.is_empty() {
            out.push(Finding {
                file: file.path.clone(),
                line: 1,
                column: 1,
                rule: HAND_BACK.to_string(),
                message: handed.join(","),
                symbol: None,
                priority: None,
                arguments: None,
                end: None,
            });
        }
        if !crashed.is_empty() {
            out.push(Finding {
                file: file.path.clone(),
                line: 1,
                column: 1,
                rule: CRASH.to_string(),
                message: crashed.join(","),
                symbol: None,
                priority: None,
                arguments: None,
                end: None,
            });
        }
        if let Some(found) = may_report_answer {
            out.push(Finding {
                file: file.path.clone(),
                line: 1,
                column: 1,
                rule: MAY_REPORT.to_string(),
                message: found.join(","),
                symbol: None,
                priority: None,
                arguments: None,
                end: None,
            });
        }
    }
}

#[cfg(test)]
mod file_walks_tests;
#[cfg(test)]
mod scopes_tests;
#[cfg(test)]
mod selection_tests;
