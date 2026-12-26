mod own_java_rules;

const RULE: &str = "CostlyObjectPerStep";
const HEAD: &str = "package shop;

import java.text.*;
import java.util.*;
import java.util.stream.*;
import javax.xml.XMLConstants;
import javax.xml.parsers.*;
import javax.xml.transform.*;
import javax.xml.validation.SchemaFactory;

class Case {
    record Order(String id, String currency, double total, Date paidAt, Locale locale) {}

    static void use(Object value) {}

";

#[test]
fn formats_and_factories_built_again_for_every_element_are_reported() {
    own_java_rules::check(
        RULE,
        HEAD,
        "reported",
        include_str!("costly_object_per_step/reported.txt"),
    );
}

#[test]
fn single_varying_and_kept_objects_are_left_alone() {
    own_java_rules::check(RULE, HEAD, "silent", include_str!("costly_object_per_step/silent.txt"));
}
