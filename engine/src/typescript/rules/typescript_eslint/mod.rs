//! typescript-eslint 8 rules the preset enables that oxlint would run as the weaker ESLint core rule of the same name,
//! ported (MIT) and reported under the plugin's own ids.
mod class_members;

pub const RULES: [(&str, super::Rule); 1] = [(class_members::RULE, class_members::check)];
