//! What a method of another class changes is cached for the run.
use super::JUDGED;
use crate::engine::finding::Finding;
use crate::java::spotbugs::SpotBugs;
use crate::java::spotbugs::nulls::elsewhere::PARSES;
use crate::java::test_run::run;

fn caller(name: &str, methods: usize) -> String {
    let walks: String = (0..methods)
        .map(|at| format!("    int walk{at}(int depth) {{\n        if (left == 1) {{\n            b.step(depth);\n            if (left == 1) {{\n                return 2;\n            }}\n        }}\n        return depth;\n    }}\n"))
        .collect();
    format!(
        "package p;\n\npublic class {name} {{\n    int left;\n    final B b = new B();\n\n    void set() {{ left = 2; }}\n\n{walks}}}\n"
    )
}

fn step(body: &str) -> String {
    format!(
        "package p;\n\npublic class B {{\n    A a;\n    int seen;\n\n    int step(int depth) {{\n        {body}\n    }}\n}}\n"
    )
}

fn judged(sources: &[(&str, String)], name: &str) -> (usize, Vec<(String, usize)>) {
    JUDGED.with(|judged| judged.set(0));
    let found = run(name, sources, &SpotBugs::default());
    let lines = found
        .iter()
        .map(|finding: &Finding| (finding.rule.to_string(), finding.line))
        .collect();
    (JUDGED.with(|judged| judged.get()), lines)
}

#[test]
fn many_callers_of_a_method_that_changes_a_field_judge_it_as_often_as_one() {
    let sources = |methods| {
        [
            ("A.java", caller("A", methods)),
            ("B.java", step("seen = depth;\n        return depth;")),
        ]
    };
    let (one, _) = judged(&sources(1), "one-caller");
    assert!(one >= 1, "the call is judged from its own file");
    assert_eq!(judged(&sources(30), "many-callers").0, one);
}

#[test]
fn many_methods_of_another_file_are_judged_from_one_parse() {
    let calls: String = (0..20).map(|at| format!("    int walk{at}() {{\n        if (left == 1) {{\n            b.step{at}();\n            if (left == 1) {{\n                return 2;\n            }}\n        }}\n        return 1;\n    }}\n")).collect();
    let steps: String = (0..20)
        .map(|at| format!("    void step{at}() {{ seen = {at}; }}\n"))
        .collect();
    let caller = format!(
        "package p;\n\npublic class A {{\n    int left;\n    final B b = new B();\n\n    void set() {{ left = 2; }}\n\n{calls}}}\n"
    );
    PARSES.with(|parses| parses.set(0));
    let (methods, _) = judged(
        &[
            ("A.java", caller),
            (
                "B.java",
                format!("package p;\n\npublic class B {{\n    int seen;\n\n{steps}}}\n"),
            ),
        ],
        "many-methods",
    );
    assert!(methods >= 20, "each method is judged");
    assert_eq!(PARSES.with(|parses| parses.get()), 1);
}
