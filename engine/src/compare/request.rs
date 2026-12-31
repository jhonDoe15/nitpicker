//! What the request holds: the findings as analyzers report them, the moves git found and what the change touched.
use serde::Deserialize;

pub type Pairs = Vec<(String, String)>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub base: Vec<Finding>,
    pub head: Vec<Finding>,
    #[serde(default)]
    pub renames: Pairs,
    #[serde(default)]
    pub directories: Pairs,
    #[serde(default)]
    pub packages: Pairs,
    pub declared: Option<Declared>,
    pub touched: Option<Touched>,
    /// Head findings, by place, that the base could not report either way.
    #[serde(default)]
    pub unknown: Vec<usize>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Declared {
    pub names: Pairs,
    pub bare: Vec<(String, (String, String))>,
    pub file_packages: Vec<(String, Pairs)>,
    pub covered: Vec<String>,
    pub folders: Pairs,
    pub package_dirs: Vec<String>,
}

/// `strict` and `meet` name head findings by their place in `head`.
#[derive(Deserialize)]
pub struct Touched {
    pub files: Vec<(String, Changed)>,
    #[serde(default)]
    pub strict: Vec<usize>,
    #[serde(default)]
    pub meet: Vec<usize>,
    /// The text of a line as formatters cannot change it: side (`true` for head), head path, line, first column.
    #[serde(default)]
    pub texts: Vec<(bool, String, i64, i64, String)>,
}

#[derive(Deserialize)]
pub struct Changed {
    pub added: bool,
    #[serde(default)]
    pub ranges: Vec<(i64, i64)>,
    #[serde(default)]
    pub inserted: Vec<(i64, i64)>,
    #[serde(default)]
    pub deletions: Vec<i64>,
    pub hunks: Option<Vec<(i64, i64, i64, i64)>>,
    #[serde(default)]
    pub carried: Vec<(i64, i64)>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub tool: String,
    pub rule: String,
    pub path: String,
    pub identity: String,
    pub message: String,
    pub classification: String,
    pub symbol: Option<String>,
    pub metric: Option<Metric>,
    pub ratchet: Option<Ratchet>,
    pub anchor: Option<Anchor>,
    pub cause: Option<Cause>,
    pub tokens: Option<Vec<String>>,
    pub location: Option<Location>,
    pub allowed_form: Option<String>,
    #[serde(default)]
    pub tool_not_run: bool,
    pub not_run_scope: Option<Vec<String>>,
    pub not_run_identity_prefix: Option<String>,
}

impl Finding {
    pub fn line(&self) -> Option<i64> {
        self.location.as_ref().and_then(|location| location.line)
    }

    pub fn column(&self) -> Option<i64> {
        self.location.as_ref().and_then(|location| location.column)
    }
}

#[derive(Deserialize, Clone)]
pub struct Metric {
    pub name: String,
    pub value: f64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Location {
    pub line: Option<i64>,
    pub end_line: Option<i64>,
    pub column: Option<i64>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Ratchet {
    pub key: String,
    pub value: f64,
    pub folder_files: Option<f64>,
    pub declaration_key: Option<String>,
    pub worse_message: Option<String>,
    pub worse_allowed_form: Option<String>,
    pub growth_advice: Option<String>,
    pub growth_allowed_form: Option<String>,
    #[serde(default)]
    pub existing_code_only: bool,
    #[serde(default)]
    pub path_is_folder: bool,
    #[serde(default)]
    pub divisible: bool,
    pub must_keep_unchanged_lines: Option<Vec<LineSpan>>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LineSpan {
    pub path: String,
    pub start_line: i64,
    pub end_line: i64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Anchor {
    pub key: String,
    #[serde(default)]
    pub require_unchanged_line: bool,
    #[serde(default)]
    pub other_keys: Vec<String>,
    pub move_key: Option<String>,
}

#[derive(Deserialize, Clone)]
pub struct Cause {
    pub units: Vec<Unit>,
    pub folders: Vec<String>,
}

#[derive(Deserialize, Clone)]
pub struct Unit {
    pub unit: String,
    pub folders: Vec<String>,
}
