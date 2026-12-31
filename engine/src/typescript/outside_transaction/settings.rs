use regex::Regex;
use std::sync::LazyLock;

static SOURCE_TYPE: LazyLock<Regex> = LazyLock::new(|| {
    let opener = r"(?:new\s+DataSource|TypeOrmModule\s*\.\s*forRoot(?:Async)?)\s*\(\s*\{[^}]*?";
    Regex::new(&format!(r#"{opener}\btype\s*:\s*['"]([\w-]+)['"]"#)).expect("valid")
});

#[derive(Default, Clone, Copy)]
pub struct Settings {
    pub sequelize_cls: bool,
    pub typeorm_single_connection: bool,
}

fn embedded(kind: &str) -> bool {
    matches!(
        kind,
        "sqlite" | "better-sqlite3" | "sqljs" | "expo" | "capacitor" | "cordova" | "react-native"
    )
}

pub fn read<'t>(texts: impl Iterator<Item = &'t str>) -> Settings {
    let mut settings = Settings::default();
    let mut sources = Vec::new();
    for text in texts {
        settings.sequelize_cls |= text.contains(".useCLS(");
        sources.extend(SOURCE_TYPE.captures_iter(text).map(|found| embedded(&found[1])));
    }
    settings.typeorm_single_connection = !sources.is_empty() && sources.iter().all(|embedded| *embedded);
    settings
}
