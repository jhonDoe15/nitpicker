//! What `misstated-limit` reports and leaves alone. `« »` in a case marks the limit it reports, as the check
//! writes it; a case without marks is silent.
mod marked_cases;

const COMMAND: &str = "misstated-limit";

macro_rules! cases {
    ($name:ident, $file:literal) => {
        #[test]
        fn $name() {
            let text = include_str!(concat!("misstated_limit/", $file, ".txt"));
            marked_cases::assert_cases(COMMAND, stringify!($name), text);
        }
    };
}

cases!(a_limit_and_a_text_in_one_call_or_object_are_compared, "reported/calls");
cases!(a_limit_and_a_text_in_an_annotation_are_compared, "reported/annotations");
cases!(a_script_condition_and_the_text_of_its_refusal_are_compared, "reported/conditions");
cases!(a_java_condition_and_the_text_of_its_refusal_are_compared, "reported/conditions-java");
cases!(a_limit_and_a_text_in_a_rust_attribute_are_compared, "reported/attributes");

cases!(one_limit_said_in_two_ways_is_silent, "silent/same-limit");
cases!(a_text_in_another_unit_is_silent, "silent/units");
cases!(a_count_that_starts_or_ends_elsewhere_is_silent, "silent/counting");
cases!(a_number_that_is_not_this_limit_is_silent, "silent/other-meaning");
cases!(code_that_does_not_show_enough_is_silent, "silent/unclear");

cases!(right_and_wrong_texts_of_a_sign_up_form_are_told_apart, "mixed/sign-up-form");
cases!(right_and_wrong_texts_of_a_shop_request_are_told_apart, "mixed/shop-request");
cases!(right_and_wrong_texts_of_rust_requests_are_told_apart, "mixed/server");
