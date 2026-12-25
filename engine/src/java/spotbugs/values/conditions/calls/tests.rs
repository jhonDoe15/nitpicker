//! What a method of another class changes is cached for the run.
use super::PARSED;
use crate::engine::finding::Finding;
use crate::java::spotbugs::SpotBugs;
use crate::java::test_run::run;

fn caller(name: &str, methods: usize) -> String {
    let walks: String = (0..methods)
        .map(|at| format!("    int walk{at}(int depth) {{\n        if (left == 1) {{\n            b.step(depth);\n            if (left == 1) {{\n                return 2;\n            }}\n        }}\n        return depth;\n    }}\n"))
        .collect();
    format!("package p;\n\npublic class {name} {{\n    int left;\n    final B b = new B();\n\n    void set() {{ left = 2; }}\n\n{walks}}}\n")
}

fn step(body: &str) -> String {
    format!("package p;\n\npublic class B {{\n    A a;\n    int seen;\n\n    int step(int depth) {{\n        {body}\n    }}\n}}\n")
}

fn judged(sources: &[(&str, String)], name: &str) -> (usize, Vec<(String, usize)>) {
    PARSED.with(|parsed| parsed.set(0));
    let found = run(name, sources, &SpotBugs::default());
    let lines = found.iter().map(|finding: &Finding| (finding.rule.to_string(), finding.line)).collect();
    (PARSED.with(|parsed| parsed.get()), lines)
}

#[test]
fn many_callers_of_a_method_that_changes_a_field_parse_its_file_as_often_as_one() {
    let sources = |methods| [("A.java", caller("A", methods)), ("B.java", step("seen = depth;\n        return depth;"))];
    let (one, _) = judged(&sources(1), "one-caller");
    assert!(one >= 1, "the call is judged from its own file");
    assert_eq!(judged(&sources(30), "many-callers").0, one);
}
