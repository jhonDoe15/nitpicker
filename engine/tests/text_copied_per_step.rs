mod own_java_rules;

const RULE: &str = "TextCopiedPerStep";
const HEAD: &str = "package shop;

import java.util.*;
import java.util.stream.*;

class Case {
    record User(String id, String name, boolean active) {}

    static void use(Object value) {}

";

#[test]
fn text_that_is_copied_on_every_step_is_reported() {
    own_java_rules::check(
        RULE,
        HEAD,
        "reported",
        include_str!("text_copied_per_step/reported.txt"),
    );
}

#[test]
fn single_short_and_new_texts_are_left_alone() {
    own_java_rules::check(RULE, HEAD, "silent", include_str!("text_copied_per_step/silent.txt"));
}
