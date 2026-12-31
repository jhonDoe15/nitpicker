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
    let (mut embedded_sources, mut server_sources) = (0, 0);
    for text in texts {
        settings.sequelize_cls |= text.contains(".useCLS(");
        for found in SOURCE_TYPE.captures_iter(text) {
            match embedded(&found[1]) {
                true => embedded_sources += 1,
                false => server_sources += 1,
            }
        }
    }
    settings.typeorm_single_connection = embedded_sources > 0 && server_sources == 0;
    settings
}
