use super::super::XPathRules;
use super::{Prepared, STORE, Store};
use crate::engine::request::Request;
use crate::engine::stop;
use std::sync::{Arc, Mutex, PoisonError};

/// Serializes tests that assert on process-wide `STORE` counters.
static CACHE_TEST: Mutex<()> = Mutex::new(());

fn request(name: &str, text: &str, only: Option<&str>) -> Request {
    let path = std::env::temp_dir().join(format!("np-prepared-{}-{name}", std::process::id()));
    std::fs::write(&path, text).expect("rule file");
    let request = Request::default().with("--xpath-rules", &path.display().to_string());
    only.map_or(request.clone(), |only| request.with("--xpath-only", only))
}

fn rule_json(name: &str, xpath: &str, exclude: &[&str], extra: &str) -> String {
    let excludes: Vec<String> = exclude.iter().map(|pattern| format!(r#""{pattern}""#)).collect();
    let comma = if extra.is_empty() { "" } else { "," };
    format!(
        r#"{{"name":"{name}","xpath":"{xpath}","exclude":[{}]{comma}{extra}}}"#,
        excludes.join(",")
    )
}

fn rules(name: &str, items: &[String], only: Option<&str>) -> XPathRules {
    let text = format!("[{}]", items.join(","));
    XPathRules::from_env(&request(name, &text, only)).expect("rules")
}

fn prepared_count() -> usize {
    STORE.lock().unwrap_or_else(PoisonError::into_inner).prepared_rules
}

#[test]
fn modules_with_different_scopes_and_overlapping_lists_prepare_each_distinct_rule_once() {
    let _guard = CACHE_TEST.lock().unwrap_or_else(PoisonError::into_inner);
    let before = prepared_count();
    let mod1 = rules(
        "mod1.json",
        &[
            rule_json("MultiScopeA", "//ClassBody", &[r"/repo/mod1/src/test/.*"], ""),
            rule_json("MultiScopeB", "//Block", &[r"/repo/mod1/src/main/.*"], ""),
        ],
        None,
    );
    assert_eq!(prepared_count() - before, 2);

    let mod2 = rules(
        "mod2.json",
        &[
            rule_json("MultiScopeA", "//ClassBody", &[r"/repo/mod2/src/test/.*"], ""),
            rule_json("MultiScopeB", "//Block", &[r"/repo/mod2/src/main/.*"], ""),
        ],
        None,
    );
    assert_eq!(
        prepared_count() - before,
        2,
        "changing per-module exclude paths must not prepare the rules again"
    );
    assert!(Arc::ptr_eq(
        &mod1.prepared.entries[0].rule,
        &mod2.prepared.entries[0].rule
    ));
    assert!(Arc::ptr_eq(
        &mod1.prepared.entries[1].rule,
        &mod2.prepared.entries[1].rule
    ));
    assert_eq!(
        mod1.prepared.scopes.covering("/repo/mod1/src/test/A.java"),
        [false, true]
    );
    assert_eq!(
        mod2.prepared.scopes.covering("/repo/mod1/src/test/A.java"),
        [true, true]
    );
    assert_eq!(
        mod2.prepared.scopes.covering("/repo/mod2/src/test/A.java"),
        [false, true]
    );

    let mod3 = rules(
        "mod3.json",
        &[
            rule_json(
                "MultiScopeA",
                "//ClassBody",
                &[r"/repo/mod3/src/test/.*"],
                r#""properties":{"springData":{"type":"Boolean","value":"true"}}"#,
            ),
            rule_json("MultiScopeB", "//Block", &[r"/repo/mod3/src/main/.*"], ""),
            rule_json("MultiScopeC", "//IfStatement", &[r"/repo/mod3/src/test/.*"], ""),
        ],
        None,
    );
    assert_eq!(
        prepared_count() - before,
        4,
        "only the overridden property variant and the added rule are prepared"
    );
    assert!(!Arc::ptr_eq(
        &mod1.prepared.entries[0].rule,
        &mod3.prepared.entries[0].rule
    ));
    assert!(Arc::ptr_eq(
        &mod1.prepared.entries[1].rule,
        &mod3.prepared.entries[1].rule
    ));

    let mod4 = rules(
        "mod4.json",
        &[
            rule_json("MultiScopeA", "//ClassBody", &[r"/repo/mod4/src/test/.*"], ""),
            rule_json("MultiScopeD", "//ForStatement", &[r"/repo/mod4/src/test/.*"], ""),
        ],
        None,
    );
    assert_eq!(prepared_count() - before, 5);
    assert!(Arc::ptr_eq(
        &mod1.prepared.entries[0].rule,
        &mod4.prepared.entries[0].rule
    ));

    let _mod5 = rules(
        "mod5.json",
        &[
            rule_json("MultiScopeA", "//ClassBody", &[r"/repo/mod5/src/test/.*"], ""),
            rule_json("MultiScopeB", "//Block", &[r"/repo/mod5/src/main/.*"], ""),
        ],
        Some("MultiScopeB"),
    );
    assert_eq!(
        prepared_count() - before,
        5,
        "returning to an earlier rule set or narrowing with --xpath-only prepares nothing"
    );
}

#[test]
fn another_selection_or_rule_field_gets_rules_of_its_own() {
    let _guard = CACHE_TEST.lock().unwrap_or_else(PoisonError::into_inner);
    let base = vec![
        rule_json("SelectA", "//ClassBody", &[], r#""message":"msg-a""#),
        rule_json("SelectB", "//Block", &[], r#""message":"msg-b""#),
    ];
    let names = |rules: &XPathRules| {
        let rule = |at| rules.prepared.rule(at);
        (0..rules.prepared.entries.len())
            .map(|at| (rule(at).name.clone(), rule(at).message.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(&rules("sel-all.json", &base, None)),
        vec![
            ("SelectA".to_string(), "msg-a".to_string()),
            ("SelectB".to_string(), "msg-b".to_string()),
        ]
    );
    assert_eq!(
        names(&rules("sel-only.json", &base, Some("SelectB"))),
        vec![("SelectB".to_string(), "msg-b".to_string())]
    );
    let changed = vec![
        rule_json("SelectA", "//ClassBody", &[], r#""message":"msg-a-v2""#),
        rule_json("SelectC", "//Block", &[], r#""message":"msg-c""#),
    ];
    assert_eq!(
        names(&rules("sel-changed.json", &changed, None)),
        vec![
            ("SelectA".to_string(), "msg-a-v2".to_string()),
            ("SelectC".to_string(), "msg-c".to_string()),
        ]
    );
}

#[test]
fn a_request_without_a_list_never_interferes_with_a_list() {
    let _guard = CACHE_TEST.lock().unwrap_or_else(PoisonError::into_inner);
    let text = format!(
        "[{}]",
        [
            rule_json("AfterNoneA", "//ClassBody", &[], ""),
            rule_json("AfterNoneB", "//Block", &[], ""),
        ]
        .join(",")
    );
    let req = request("none.json", &text, None);
    let none = XPathRules::none(&req);
    assert!(none.prepared.entries.is_empty());
    let loaded = XPathRules::from_env(&req).expect("rules");
    assert_eq!(loaded.prepared.entries.len(), 2);
}

#[test]
fn broken_scope_on_a_cached_rule_hands_back_vouched_and_refuses_unvouched() {
    let _guard = CACHE_TEST.lock().unwrap_or_else(PoisonError::into_inner);
    let valid_vouched = rules(
        "scope-vouched-ok.json",
        &[rule_json(
            "ScopedVouched",
            "//ClassBody",
            &[r"/mod1/test/.*"],
            r#""vouch":true"#,
        )],
        None,
    );
    assert_eq!(valid_vouched.prepared.held, [None]);

    let bad_vouched = rules(
        "scope-vouched-bad.json",
        &[rule_json("ScopedVouched", "//ClassBody", &["("], r#""vouch":true"#)],
        None,
    );
    assert!(Arc::ptr_eq(
        &valid_vouched.prepared.entries[0].rule,
        &bad_vouched.prepared.entries[0].rule
    ));
    assert!(
        bad_vouched.prepared.held[0]
            .as_deref()
            .is_some_and(|reason| reason.starts_with("path pattern cannot be read:"))
    );

    let _valid_unvouched = rules(
        "scope-plain-ok.json",
        &[rule_json("ScopedPlain", "//ClassBody", &[r"/mod1/test/.*"], "")],
        None,
    );
    let refused = stop::family(|| {
        rules(
            "scope-plain-bad.json",
            &[rule_json("ScopedPlain", "//ClassBody", &["("], "")],
            None,
        )
    });
    assert!(refused.is_err());
}

#[test]
fn duplicate_rules_in_one_list_keep_their_own_scopes() {
    let _guard = CACHE_TEST.lock().unwrap_or_else(PoisonError::into_inner);
    let before = prepared_count();
    let dup = rules(
        "dup.json",
        &[
            rule_json("DupRule", "//ClassBody", &[r"/repo/test/.*"], ""),
            rule_json("DupRule", "//ClassBody", &[r"/repo/main/.*"], ""),
        ],
        None,
    );
    assert_eq!(prepared_count() - before, 1);
    assert_eq!(dup.prepared.scopes.covering("/repo/test/A.java"), [false, true]);
    assert_eq!(dup.prepared.scopes.covering("/repo/main/A.java"), [true, false]);
}

#[test]
fn store_overflow_clears_the_store_and_keeps_older_prepared_sets_working() {
    let parse = |items: &[String]| -> Vec<super::super::Written> {
        serde_json::from_str(&format!("[{}]", items.join(","))).expect("written")
    };
    let mut store = Store::default();
    let list1 = parse(&[
        rule_json("CapA", "//ClassBody", &[], ""),
        rule_json("CapB", "//Block", &[], ""),
    ]);
    let refs1: Vec<_> = list1.iter().collect();
    let p1 = store.prepare(&refs1, 2).expect("p1");

    let list2 = parse(&[
        rule_json("CapC", "//IfStatement", &[], ""),
        rule_json("CapD", "//ForStatement", &[], ""),
    ]);
    let refs2: Vec<_> = list2.iter().collect();
    let p2 = store.prepare(&refs2, 2).expect("p2");

    let list3 = parse(&[
        rule_json("CapA", "//ClassBody", &[], ""),
        rule_json("CapB", "//Block", &[], ""),
        rule_json("CapE", "//WhileStatement", &[], ""),
    ]);
    let refs3: Vec<_> = list3.iter().collect();
    let p3 = store.prepare(&refs3, 2).expect("p3");
    let compiled_before = store.prepared_rules;
    store.prepare(&refs3, 2).expect("p3 again");
    assert_eq!(
        store.prepared_rules - compiled_before,
        1,
        "only the rule beyond the limit is recompiled, so repeating a list does not thrash"
    );

    let mut dup_store = Store::default();
    let with_dups = parse(&[
        rule_json("CapA", "//ClassBody", &[], ""),
        rule_json("CapB", "//Block", &[], ""),
        rule_json("CapB", "//Block", &[], ""),
    ]);
    let dup_refs: Vec<_> = with_dups.iter().collect();
    dup_store.prepare(&dup_refs, 2).expect("dups");
    assert_eq!(dup_store.prepared_rules, 2);

    let names = |prepared: &Prepared| -> Vec<String> {
        (0..prepared.entries.len())
            .map(|at| prepared.rule(at).name.clone())
            .collect()
    };
    assert_eq!(names(&p1), ["CapA", "CapB"]);
    assert_eq!(names(&p2), ["CapC", "CapD"]);
    assert_eq!(names(&p3), ["CapA", "CapB", "CapE"]);
}
