//! The rule's options, read from the `no-magic-numbers.options` setting: the options object as JSON.
use super::numbers::Number;

#[derive(Default)]
pub struct Options {
    pub detect_objects: bool,
    pub enforce_const: bool,
    pub ignore: Vec<Number>,
    pub ignore_array_indexes: bool,
    pub ignore_default_values: bool,
    pub ignore_class_field_initial_values: bool,
    pub ignore_enums: bool,
    pub ignore_numeric_literal_types: bool,
    pub ignore_readonly_class_properties: bool,
    pub ignore_type_indexes: bool,
}

impl Options {
    pub fn of(text: Option<&str>) -> Options {
        let value: serde_json::Value = text
            .and_then(|text| serde_json::from_str(text).ok())
            .unwrap_or_default();
        let flag = |key: &str| value.get(key).and_then(serde_json::Value::as_bool) == Some(true);
        let ignore = value
            .get("ignore")
            .and_then(serde_json::Value::as_array)
            .map(|items| items.iter().filter_map(Number::of_option).collect())
            .unwrap_or_default();
        Options {
            detect_objects: flag("detectObjects"),
            enforce_const: flag("enforceConst"),
            ignore,
            ignore_array_indexes: flag("ignoreArrayIndexes"),
            ignore_default_values: flag("ignoreDefaultValues"),
            ignore_class_field_initial_values: flag("ignoreClassFieldInitialValues"),
            ignore_enums: flag("ignoreEnums"),
            ignore_numeric_literal_types: flag("ignoreNumericLiteralTypes"),
            ignore_readonly_class_properties: flag("ignoreReadonlyClassProperties"),
            ignore_type_indexes: flag("ignoreTypeIndexes"),
        }
    }

    pub fn ignores(&self, value: &Number) -> bool {
        self.ignore.contains(value)
    }
}
