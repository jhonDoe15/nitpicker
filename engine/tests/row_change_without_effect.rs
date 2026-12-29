//! What `row-change-without-effect` reports and leaves alone. `« »` in a case marks the change it reports; a case
//! without marks is silent. Every case is a project of its own.
mod row_change;

use row_change::assert_cases;

macro_rules! cases {
    ($name:ident, $file:literal) => {
        #[test]
        fn $name() {
            assert_cases(
                stringify!($name),
                include_str!(concat!("row_change/", $file, ".txt")),
            );
        }
    };
}

cases!(a_row_is_known_by_the_query_that_gives_it, "reported/queries");
cases!(a_row_is_known_by_the_model_however_it_is_made, "reported/models");
cases!(every_way_to_delete_a_field_of_the_row_does_nothing, "reported/forms");
cases!(rows_inside_a_row_and_this_in_a_model_are_rows_too, "reported/inside");
cases!(a_value_that_the_schema_does_not_name_is_lost, "reported/unknown-fields");

cases!(a_plain_copy_of_the_row_can_be_changed, "silent/copies");
cases!(a_delete_that_works_or_hides_nothing_is_silent, "silent/deletes");
cases!(
    a_value_that_is_read_or_may_be_in_the_schema_is_silent,
    "silent/unknown-fields"
);
cases!(
    a_model_that_can_do_more_than_its_schema_shows_is_silent,
    "silent/models"
);
cases!(
    rows_of_other_libraries_and_plain_objects_are_silent,
    "silent/other-objects"
);
cases!(code_that_does_not_show_enough_is_silent, "silent/unclear");

cases!(
    right_and_wrong_changes_of_an_express_app_are_told_apart,
    "mixed/express-app"
);
cases!(right_and_wrong_changes_of_a_nest_app_are_told_apart, "mixed/nest-app");
cases!(
    right_and_wrong_changes_of_a_sequelize_app_are_told_apart,
    "mixed/sequelize-app"
);
