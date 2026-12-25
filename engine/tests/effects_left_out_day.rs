//! `LastDayLeftOut` (#6191) for Java: a range of days whose last day is compared at midnight, so that everything that
//! happened during that day is missing. Every line of the cases that ends in `// reported` is one finding, and no other
//! line is. Most cases are shortened from public projects.
mod effects_cases;

use effects_cases::{Cases, places, timed, work_folder};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

const RULE: &str = "LastDayLeftOut";
const FOLDER: &str = "left_out_day";
const OFFICE: Cases = Cases {
    folder: FOLDER,
    package: "office",
    name: "office",
};
const SHOP: Cases = Cases {
    folder: FOLDER,
    package: "shop",
    name: "shop",
};

fn office() -> &'static [Value] {
    static ROWS: OnceLock<Vec<Value>> = OnceLock::new();
    ROWS.get_or_init(|| OFFICE.rows(&[]))
}

/// The lines of one file that are marked and the lines that are reported have to be the same.
fn compare(cases: &Cases, rows: &[Value], class: &str) {
    let file = format!("{class}.java");
    let of_file = |places: Vec<(String, u64)>| places.into_iter().filter(|(name, _)| *name == file).collect::<Vec<_>>();
    assert_eq!(of_file(places(rows, RULE)), of_file(cases.marked()));
}

macro_rules! files {
    ($cases:expr, $rows:expr; $($name:ident $class:literal)*) => {
        $(#[test]
        fn $name() {
            compare(&$cases, &$rows, $class);
        })*
    };
}

files!(OFFICE, office();
    a_picked_last_day_in_a_query_is_reported "Queries"
    every_way_to_write_midnight_is_reported "Conversions"
    last_days_from_requests_text_and_calendars_are_reported "Ends"
    a_day_that_the_handler_or_a_helper_converts_is_reported_there "Paths"
    a_day_that_the_service_converts_is_reported_there "PathService"
    criteria_and_query_dsl_are_read "Builders"
    mybatis_and_plain_sql_are_read "Refunds"
    documents_and_filters_in_the_code_are_read "InMemory"
    a_day_after_the_last_or_an_unclear_day_is_silent "SilentEnds"
    open_ends_whole_days_and_single_cutoffs_are_silent "SilentQueries"
    a_day_converted_for_a_service_that_adds_one_is_silent "SilentPaths"
    a_service_whose_caller_adds_the_day_is_silent "SilentPathService"
    parameters_that_are_set_one_by_one_are_read "ManagedQueries"
    columns_of_days_that_are_set_from_the_clock_are_silent "SilentColumns"
    a_moment_that_is_moved_or_named_as_open_is_silent "SilentMoments"
);
#[test]
fn nothing_else_in_the_office_is_reported() {
    assert_eq!(places(office(), RULE), OFFICE.marked());
}

#[test]
fn nothing_else_in_the_shop_is_reported() {
    assert_eq!(places(&SHOP.rows(&[]), RULE), SHOP.marked());
}

/// What the message is made of, besides the method.
fn facts(method: &str) -> Value {
    let of_method = |row: &&Value| row["rule"] == RULE && row["method"] == method;
    let found: Vec<&Value> = office().iter().filter(of_method).collect();
    let [row] = found[..] else {
        panic!("{method}: {found:?}")
    };
    json!({ "value": row["value"], "reason": row["reason"], "detail": row["detail"] })
}

fn expected(method: &str, value: &str, reason: &str) -> Value {
    json!({ "value": value, "reason": reason, "detail": format!("{method}|{value}") })
}

macro_rules! rows {
    ($($name:ident $method:literal $value:literal $reason:literal)*) => {
        $(#[test]
        fn $name() {
            assert_eq!(facts($method), expected($method, $value, $reason));
        })*
    };
}

rows! {
    a_row_names_the_column_of_a_derived_query "Queries.derivedBetween" "Payment.paidAt" "picked"
    a_row_names_the_column_of_a_written_query "Queries.writtenPair" "Payment.paidAt" "picked"
    a_row_names_the_column_of_native_sql "Queries.nativeSql" "payment.paid_at" "picked"
    a_row_names_the_column_of_a_criteria_condition "Builders.criteriaBetween" "Payment.paidAt" "picked"
    a_row_names_the_column_of_a_mapper "Refunds.statement" "refund.sent_at" "picked"
    a_row_names_the_getter_that_a_wrapper_uses "Refunds.wrapperBetween" "Refund.sentAt" "picked"
    a_row_names_the_getter_that_a_filter_uses "InMemory.filtered" "Payment.paidAt" "picked"
    a_row_belongs_to_the_method_that_converts_the_day "Paths.convertedByTheHandler" "Payment.paidAt" "picked"
    a_row_knows_the_last_day_of_a_month "Ends.lastDayOfAMonth" "Payment.paidAt" "lastDay"
    a_row_knows_the_last_day_with_an_open_end "Ends.lastDayOfAMonthWithAnOpenEnd" "Payment.paidAt" "lastDay"
    a_row_knows_a_range_that_is_always_empty "Ends.theSameDayTwice" "Payment.paidAt" "sameDay"
}

const REPOSITORY: &str = "package grown;

import java.time.LocalDate;
import java.time.LocalDateTime;
import java.util.List;
import jakarta.persistence.Entity;
import jakarta.persistence.Id;
import org.hibernate.annotations.CreationTimestamp;
import org.springframework.data.jpa.repository.JpaRepository;

public class Grown {
    @Entity
    public static class Sale {
        @Id
        Long id;
        @CreationTimestamp
        LocalDateTime soldAt;
    }

    public interface Sales extends JpaRepository<Sale, Long> {
        List<Sale> findBySoldAtBetween(LocalDateTime from, LocalDateTime to);
    }

    private final Sales sales;

    public Grown(Sales sales) {
        this.sales = sales;
    }
";
const QUERY: &str = "return sales.findBySoldAtBetween(from.atStartOfDay(), end.atStartOfDay());";

fn grown(name: &str, methods: &str) -> (usize, Duration) {
    let root = work_folder(FOLDER, name);
    let source: PathBuf = root.join("Grown.java");
    std::fs::write(&source, format!("{REPOSITORY}\n{methods}\n}}\n")).expect("source");
    let (rows, taken) = timed(&root, FOLDER, &[source], &[]);
    (places(&rows, RULE).len(), taken)
}

/// The day is replaced or kept by each of `count` conditions, which doubles the paths each time.
fn reassigned(count: usize) -> String {
    let steps: String = (0..count)
        .map(|at| format!("if (flags[{at}]) {{ end = end == null ? to : end; }}\n"))
        .collect();
    format!(
        "public List<Sale> sold(LocalDate from, LocalDate to, boolean[] flags) {{\nLocalDate end = to;\n{steps}{QUERY}\n}}"
    )
}

/// Each method calls the next one from two places, which doubles the call paths each time.
fn chained(count: usize, first_end: &str) -> String {
    let steps: String = (0..count)
        .map(|at| {
            let next = format!("step{}(from, end)", at + 1);
            format!(
                "private List<Sale> step{at}(LocalDate from, LocalDate end) {{\n\
                 return from.isLeapYear() ? {next} : {next};\n}}\n"
            )
        })
        .collect();
    format!(
        "public List<Sale> sold(LocalDate from, LocalDate to) {{\nreturn step0(from, {first_end});\n}}\n{steps}\
         private List<Sale> step{count}(LocalDate from, LocalDate end) {{\n{QUERY}\n}}"
    )
}

/// Far more than a run needs, and far less than one that doubles its work at each step.
const LIMIT: Duration = Duration::from_secs(10);

#[test]
fn a_day_that_forty_conditions_may_replace_does_not_double_the_work() {
    let (_, small) = grown("reassigned-small", &reassigned(1));
    let (found, large) = grown("reassigned", &reassigned(40));
    assert_eq!(found, 1);
    assert!(large < small + LIMIT, "{large:?} after {small:?}");
}

#[test]
fn a_day_from_the_far_end_of_two_hundred_calls_does_not_double_the_work() {
    let (_, small) = grown("chained-small", &chained(1, "to"));
    let (found, large) = grown("chained", &chained(200, "to.plusDays(1)"));
    assert_eq!(found, 0);
    assert!(large < small + LIMIT, "{large:?} after {small:?}");
}

#[test]
fn a_day_that_fifty_calls_hand_on_is_reported() {
    assert_eq!(grown("chained-fifty", &chained(50, "to")).0, 1);
}
