//! Ports of PMD's code style and design rules about the shape of classes, constructors, fields and returns.
mod constructors;
mod fields;
mod overriding;
mod returns;
mod singular;

use super::Port;

pub fn port(class: &str) -> Option<Port> {
    Some(match class {
        "UnnecessaryConstructorRule" => constructors::unnecessary_constructor,
        "ClassWithOnlyPrivateConstructorsShouldBeFinalRule" => constructors::only_private_constructors_should_be_final,
        "UseUtilityClassRule" => constructors::use_utility_class,
        "UnnecessaryReturnRule" => returns::unnecessary_return,
        "UnnecessaryLocalBeforeReturnRule" => returns::unnecessary_local_before_return,
        "FinalFieldCouldBeStaticRule" => fields::final_field_could_be_static,
        "UselessOverridingMethodRule" => overriding::useless_overriding_method,
        "SingularFieldRule" => singular::singular_field,
        "AtLeastOneConstructorRule" => constructors::at_least_one_constructor,
        "FieldDeclarationsShouldBeAtStartOfClassRule" => fields::fields_at_start_of_class,
        "OnlyOneReturnRule" => returns::only_one_return,
        _ => return None,
    })
}
