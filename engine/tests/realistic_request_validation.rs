//! Whole small repositories that mix requests that are checked with requests that are not.
mod request_validation;

const CASES: &str = include_str!("request_validation/cases/realistic.txt");

request_cases! { CASES:
    a_repository_with_four_applications_and_shared_request_classes,
    an_application_that_puts_its_pipes_on_single_handlers,
}
