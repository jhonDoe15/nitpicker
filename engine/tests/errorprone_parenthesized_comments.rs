//! A comment right after an opening parenthesis is not the expression in the parentheses: javac does not see it.
#[path = "support/errorprone_lines.rs"]
mod errorprone_lines;

use errorprone_lines::lines;

const LAZY: &str = "class Lazy {
  private Object value;

  Object plain() {
    if (value == null) {
      synchronized (this) {
        if (value == null) {
          value = new Object();
        }
      }
    }
    return value;
  }

  private Object noted;

  Object commented() {
    if (/* first look */ noted == null) {
      synchronized (this) {
        if (( // second look
            noted == null)) {
          noted = new Object();
        }
      }
    }
    return noted;
  }
}
";

#[test]
fn a_condition_is_read_past_a_comment_after_its_parenthesis() {
    assert_eq!(lines("DoubleCheckedLocking", &[("Lazy.java", LAZY)], &[]), [5, 18]);
}
