//! The checks this sample reaches must not walk the whole file for one member: that way a class of 24,000 generated
//! lines took 265 s.
use super::ErrorProne;
use crate::engine::source::FILE_WALKS;
use crate::java::test_run::run;

fn generated(members: usize) -> String {
    let body: String = (0..members)
        .map(|at| {
            format!(
                "  public static final int FIELD{at}_NUMBER = {at};\n  public static final int SUM{at} = FIELD{at}_NUMBER + 1;\n  private Integer value{at}_;\n  private Object Bad_name{at};\n  int read{at}(Object o) {{\n    Integer boxed{at} = 1;\n    if (o instanceof String text{at}) {{\n      return text{at}.length() + boxed{at};\n    }}\n    return value{at}_ + SUM{at};\n  }}\n"
            )
        })
        .collect();
    format!("package p;\n\npublic class Gen {{\n{body}}}\n")
}

fn walks(members: usize) -> usize {
    FILE_WALKS.with(|walks| walks.set(0));
    run(
        &format!("walks-{members}"),
        &[("Gen.java", generated(members))],
        &ErrorProne,
    );
    FILE_WALKS.with(std::cell::Cell::get)
}

#[test]
fn many_members_walk_the_file_as_often_as_few() {
    assert_eq!(walks(40), walks(2));
}
