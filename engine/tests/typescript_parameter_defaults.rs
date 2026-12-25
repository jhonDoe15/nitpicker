//! A construction that is only a parameter's default is not reported (#5064).
use std::process::Command;

#[test]
fn a_parameter_default_is_allowed_and_other_constructions_are_reported() {
    let folder = std::env::temp_dir().join(format!("nitpicker-engine-defaults-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    let source = [
        "export class Billing { constructor(private readonly client: PaymentsClient = new PaymentsClient()) {} }",
        "export function send(queue = new MessageQueue(), ...[cache = new UserCache()]: Cache[]) {}",
        "export const open = (pool = createPool()) => pool;",
        "export function own() { const client = new PaymentsClient(); return client; }",
        "export function local(options: Options) { const { cache = new UserCache() } = options; return cache; }",
        "export function wrapped(client = track(new PaymentsClient())) { return client; }",
        "export function cast(a = new PaymentsClient() as Payer, b = await createPool()) {}",
    ]
    .join("\n");
    let file = folder.join("feature.ts");
    std::fs::write(&file, source).expect("source");
    let list = folder.join("files.txt");
    std::fs::write(&list, format!("{}\tsrc/feature/feature.ts\n", file.display())).expect("list");
    let out = folder.join("report.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--files"])
        .arg(&list)
        .args([
            "--rules",
            "no-managed-resource-construction-outside-composition-roots",
            "--out",
        ])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let text = std::fs::read_to_string(&out).expect("report");
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");
    let _ = std::fs::remove_dir_all(&folder);
    let findings = report["findings"].as_array().expect("findings");
    let lines: Vec<u64> = findings.iter().filter_map(|found| found["line"].as_u64()).collect();
    assert_eq!(lines, [4, 5, 6]);
}
