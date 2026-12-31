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
    a_branch_after_a_connection_still_refuses
    the_page_as_the_base_of_a_url
}

cases! {
    silent, "silent/scanned.txt", true,
    a_proxy_written_in_tsx_that_rewrites
    a_server_made_with_a_module_chosen_at_run_time
    a_branch_that_answers_before_it_fails
    a_guard_that_lets_one_more_method_in
    a_wrapper_that_answers_a_method_itself
    a_wrapper_from_a_package
    options_that_are_filled_in_later
    a_route_in_a_well_known_folder
    the_pages_of_an_auth_library
    a_server_of_another_runtime
    a_function_that_netlify_serves
    a_middleware_that_answers_by_itself
    an_interceptor_that_a_helper_attaches
    an_address_that_climbs_or_starts_at_the_page
}

mod of_one_package {
    use crate::request_without_route::answered_in;
    use serde_json::{Value, json};

    const NEXT: &str = r#"{ "dependencies": { "next": "16.0.0" }, "scripts": { "dev": "next dev" } }"#;
    const ROUTE: (&str, &str) = (
        "apps/web/app/api/health/route.ts",
        "export async function GET() { return Response.json({}); }",
    );
    const REQUEST: &str = "export const users = () => fetch('/api/users');";
    const BROKEN: &str = "export const = ;";

    fn answer(files: &[(&str, &str)], project: &str) -> Value {
        let repository = (".git/HEAD", "");
        let files: Vec<(String, String)> = files
            .iter()
            .chain([&repository])
            .map(|(file, text)| (file.to_string(), text.to_string()))
            .collect();
        answered_in(&files, project)
    }

    fn count(report: &Value, key: &str) -> usize {
        report[key].as_array().expect(key).len()
    }

    #[test]
    fn a_folder_below_an_app_is_still_judged() {
        let files = [
            ("apps/web/package.json", NEXT),
            ROUTE,
            ("apps/web/lib/users.ts", REQUEST),
        ];
        assert_eq!(count(&answer(&files, "apps/web/lib"), "findings"), 1);
    }

    #[test]
    fn a_package_beside_an_app_has_nothing_to_report() {
        let library = json!({ "name": "ui", "dependencies": {} }).to_string();
        let files = [
            ("apps/web/package.json", NEXT),
            ROUTE,
            ("packages/ui/package.json", library.as_str()),
            ("packages/ui/users.ts", REQUEST),
            ("packages/ui/broken.ts", BROKEN),
        ];
        let report = answer(&files, "packages/ui");
        assert_eq!((count(&report, "findings"), count(&report, "handBacks")), (0, 0));
    }

    #[test]
    fn a_file_of_an_app_that_cannot_be_read_is_handed_back() {
        let files = [("apps/web/package.json", NEXT), ROUTE, ("apps/web/broken.ts", BROKEN)];
        assert_eq!(count(&answer(&files, "apps/web"), "handBacks"), 1);
    }
}
