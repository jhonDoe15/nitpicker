//! Fields that hold other classes: mapped types, inheritance, unions, maps and what is let through on purpose.
mod request_validation;

const CASES: &str = include_str!("request_validation/cases/fields.txt");

request_cases! { CASES:
    a_field_left_out_and_written_again_loses_its_decorators,
    mapped_types_inside_mapped_types_keep_a_missing_decorator,
    a_class_that_extends_another_takes_its_missing_decorator_over,
    mapped_types_keep_both_decorators,
    a_union_with_a_discriminator_picks_the_class,
    maps_sets_records_and_tuples_are_not_read,
    a_field_of_several_classes_or_a_built_type_is_unclear,
    a_nested_object_that_is_let_through_on_purpose_is_left_alone,
}
