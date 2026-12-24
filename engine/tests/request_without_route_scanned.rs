//! Which requests `request-without-route` reports in shapes that public projects turned up.
mod request_without_route;

macro_rules! cases {
    ($file:ident, $path:literal, $is_silent:literal, $($name:ident)*) => {
        mod $file {
            const CASES: &str = include_str!(concat!("request_without_route/", $path));

            $(#[test]
            fn $name() {
                crate::request_without_route::assert_case(CASES, stringify!($name));
            })*

            #[test]
            fn every_case_of_the_file_has_a_test() {
                crate::request_without_route::assert_all_tested(CASES, &[$(stringify!($name)),*], $is_silent);
            }
        }
    };
}

cases! {
    reported, "reported/scanned.txt", false,
    a_helper_chooses_the_method_by_whether_it_gets_a_body
    a_desktop_shell_that_only_looks_for_a_free_port
    a_middleware_that_checks_a_password_with_a_library
    a_setup_file_of_the_tests_that_fills_in_fetch
    a_handler_behind_a_wrapper_still_refuses
}

cases! {
    silent, "silent/scanned.txt", true,
    a_proxy_written_in_tsx_that_rewrites
    a_server_made_with_a_module_chosen_at_run_time
}
