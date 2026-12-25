use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn write(root: &Path, files: &[(&str, &str)]) -> std::path::PathBuf {
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    let list = root.join("files.txt");
    let names: Vec<&str> = files.iter().map(|(file, _)| *file).collect();
    std::fs::write(&list, names.join("\n")).expect("list");
    list
}

/// `file:line` of each finding, and the text and column of the first.
fn found(case: &str, base: &[(&str, &str)], head: &[(&str, &str)]) -> (Vec<String>, String, u64) {
    let root = std::env::temp_dir().join(format!("np-new-members-{}-{case}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (old, new) = (root.join("base"), root.join("head"));
    let (old_list, new_list) = (write(&old, base), write(&new, head));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "new-members".as_ref(),
            "--root".as_ref(),
            new.as_os_str(),
            "--files".as_ref(),
            new_list.as_os_str(),
        ])
        .args([
            "--base".as_ref(),
            old.as_os_str(),
            "--base-files".as_ref(),
            old_list.as_os_str(),
        ])
        .args(["--out".as_ref(), root.join("out.json").as_os_str()])
        .status()
        .expect("engine runs");
    assert!(status.success());
    let output: Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("out.json")).expect("output")).expect("json");
    let _ = std::fs::remove_dir_all(&root);
    let findings = output["findings"].as_array().expect("findings");
    let places = findings
        .iter()
        .map(|row| format!("{}:{}", row["file"].as_str().expect("file"), row["line"]));
    let message = findings
        .first()
        .map(|row| row["message"].as_str().expect("message").to_string());
    let column = findings.first().and_then(|row| row["column"].as_u64());
    (
        places.collect(),
        message.unwrap_or_default(),
        column.unwrap_or_default(),
    )
}

const NONE: [&str; 0] = [];
const SHARED: &str = "import type { Order } from './order';
export function label(order: Order) {
  switch (order.status) {
    case 'open': return 'Open';
    case 'paid': return 'Paid';
    default: return '';
  }
}
";

const IMPORT: &str = "import { Status } from './status';\n";

/// A switch in `label.ts` over the type in `status.ts`, which gains a member.
fn typescript(case: &str, before: &str, after: &str, switch: &str) -> Vec<String> {
    let order = (
        "order.ts",
        "import type { Status } from './status';\nexport interface Order { status: Status }\n",
    );
    let old = [("status.ts", before), order, ("label.ts", switch)];
    let new = [("status.ts", after), order, ("label.ts", switch)];
    found(case, &old, &new).0
}

fn union(case: &str, switch: &str) -> Vec<String> {
    let (before, after) = (
        "export type Status = 'open' | 'paid';\n",
        "export type Status = 'open' | 'paid' | 'held';\n",
    );
    typescript(case, before, after, switch)
}

#[test]
fn a_new_member_that_falls_into_the_default_is_reported() {
    assert_eq!(union("union", SHARED), ["label.ts:6"]);
    let list = "export const statuses = ['open', 'paid'] as const;\nexport type Status = (typeof statuses)[number];\n";
    assert_eq!(
        typescript("list", list, &list.replace("'paid'", "'paid', 'held'"), SHARED),
        ["label.ts:6"]
    );
    let zod = "export const status = z.enum(['open', 'paid']);\nexport type Status = z.infer<typeof status>;\n";
    assert_eq!(
        typescript("zod", zod, &zod.replace("'paid'", "'paid', 'held'"), SHARED),
        ["label.ts:6"]
    );
    let kind = "export enum Status { Open, Paid }\n";
    let switch = SHARED.replace("'open'", "Status.Open").replace("'paid'", "Status.Paid");
    assert_eq!(
        typescript(
            "enum",
            kind,
            &kind.replace("Paid", "Paid, Held"),
            &(IMPORT.to_string() + &switch)
        ),
        ["label.ts:7"]
    );
}

#[test]
fn a_local_variable_is_followed_to_its_value() {
    let switch = SHARED.replace(
        "  switch (order.status)",
        "  const kind = order.status || 'open';\n  switch (kind)",
    );
    assert_eq!(union("local", &switch), ["label.ts:7"]);
}

#[test]
fn a_default_that_speaks_up_is_silent() {
    let of = |case, fallback| union(case, &SHARED.replace("default: return '';", fallback));
    assert_eq!(of("throw", "default: throw new Error('no');"), NONE);
    assert_eq!(of("never", "default: return assertNever(order.status);"), NONE);
    assert_eq!(
        of("typed", "default: { const left: never = order.status; return left; }"),
        NONE
    );
    assert_eq!(
        of("logged", "default: console.warn('status', order.status); return '';"),
        NONE
    );
    assert_eq!(
        of(
            "said",
            "default: return { message: `No label found for ${order.status}` };"
        ),
        NONE
    );
    assert_eq!(of("shared", "case 'held':\n    default: return '';"), NONE);
}

#[test]
fn a_switch_that_never_named_all_or_has_another_type_is_silent() {
    assert_eq!(
        union("partial", &SHARED.replace("    case 'paid': return 'Paid';\n", "")),
        NONE
    );
    assert_eq!(
        union(
            "wider",
            &SHARED.replace("    default", "    case 'lost': return 'Lost';\n    default")
        ),
        NONE
    );
    assert_eq!(
        union(
            "handled",
            &SHARED.replace("  switch", "  if (order.status === 'held') return 'Held';\n  switch")
        ),
        NONE
    );
    assert_eq!(
        union(
            "foreign",
            &SHARED
                .replace("order: Order", "order: Mail")
                .replace("order.status", "order.box")
        ),
        NONE
    );
}

#[test]
fn a_switch_that_the_change_itself_writes_is_silent() {
    let (before, after) = (
        "export type Status = 'open' | 'paid';\n",
        "export type Status = 'open' | 'paid' | 'held';\n",
    );
    let order = (
        "order.ts",
        "import type { Status } from './status';\nexport interface Order { status: Status }\n",
    );
    let new = [("status.ts", after), order, ("label.ts", SHARED)];
    assert_eq!(found("new-file", &[("status.ts", before), order], &new).0, NONE);
    let edited = SHARED.replace("default: return ''", "default: return '-'");
    assert_eq!(
        found("edited", &[("status.ts", before), order, ("label.ts", &edited)], &new).0,
        NONE
    );
}

const JAVA: &str = "package a;
class Labels {
  String label(Order order) {
    switch (order.getStatus()) {
      case OPEN: return \"Open\";
      case PAID: return \"Paid\";
      default: return \"\";
    }
  }
}
";

fn java(case: &str, switch: &str) -> (Vec<String>, String, u64) {
    let order = (
        "a/Order.java",
        "package a;\nclass Order { Status status; Status getStatus() { return status; } }\n",
    );
    let (before, after) = (
        "package a;\nenum Status { OPEN, PAID }\n",
        "package a;\nenum Status { OPEN, PAID, HELD }\n",
    );
    let old = [("a/Status.java", before), order, ("a/Labels.java", switch)];
    let new = [("a/Status.java", after), order, ("a/Labels.java", switch)];
    found(case, &old, &new)
}

#[test]
fn java_switches_are_read_in_both_forms() {
    let (places, message, _) = java("java", JAVA);
    assert_eq!(places, ["a/Labels.java:7"]);
    assert!(
        message.contains("`case HELD`") && message.contains("`Status`"),
        "{message}"
    );
    let arrows = "package a;\nclass Labels {\n  String label(Order order) {\n    \
                  return switch (order.getStatus()) {\n      \
                  case OPEN, PAID -> \"Known\";\n      default -> \"\";\n    };\n  }\n}\n";
    assert_eq!(java("java-arrows", arrows).0, ["a/Labels.java:6"]);
    assert_eq!(
        java(
            "java-throw",
            &JAVA.replace("default: return \"\"", "default: throw new Error()")
        )
        .0,
        NONE
    );
    assert_eq!(
        java("java-shared", &JAVA.replace("default", "case HELD: default")).0,
        NONE
    );
}

#[test]
fn a_value_of_another_type_is_silent() {
    let of = |case, declared: &str, value: &str| {
        let head = format!("{IMPORT}{declared}\nexport function label({value}, other?: Status) {{");
        let switch = SHARED.replace(
            "import type { Order } from './order';\nexport function label(order: Order) {",
            &head,
        );
        union(case, &switch.replace("order.status", "it.kind"))
    };
    let ours = "interface Item { kind: Status }";
    assert_eq!(of("own", ours, "it: Item"), ["label.ts:7"]);
    assert_eq!(of("inline", "", "it: { kind: Status }"), ["label.ts:7"]);
    assert_eq!(of("inline-other", ours, "it: { kind: 'open' | 'paid' }"), NONE);
    assert_eq!(
        of(
            "discriminated",
            "type Item = { kind: 'open'; is: Status } | { kind: 'paid' };",
            "it: Item"
        ),
        NONE
    );
    assert_eq!(of("text", "interface Item { kind: string }", "it: Item"), NONE);
    assert_eq!(of("library", "import { Item } from 'some-library';", "it: Item"), NONE);
}

#[test]
fn a_destructured_value_is_followed() {
    let switch = SHARED
        .replace("(order: Order)", "({ status }: Order)")
        .replace("order.status", "status");
    assert_eq!(union("destructured", &switch), ["label.ts:6"]);
    let state = SHARED
        .replace("  switch", "  const [now] = useState<Status>('open');\n  switch")
        .replace("(order.status)", "(now)");
    assert_eq!(union("state", &(IMPORT.to_string() + &state)), ["label.ts:8"]);
}

#[test]
fn an_enum_of_the_same_name_from_elsewhere_is_silent() {
    let kind = "export enum Status { Open, Paid }\n";
    let switch = SHARED.replace("'open'", "Status.Open").replace("'paid'", "Status.Paid");
    let of = |case, import: &str| {
        typescript(
            case,
            kind,
            &kind.replace("Paid", "Paid, Held"),
            &(import.to_string() + &switch),
        )
    };
    assert_eq!(of("client", "import { Status } from '@prisma/client';\n"), NONE);
    assert_eq!(
        of("const", "const Status = { Open: 'open', Paid: 'paid' } as const;\n"),
        NONE
    );
    let order = ("order.ts", "export interface Order { status: number }\n");
    let barrel = ("index.ts", "export * from './status';\n");
    let label = "import { Status } from '.';\n".to_string() + &switch;
    let grown = kind.replace("Paid", "Paid, Held");
    let old = [("status.ts", kind), order, barrel, ("label.ts", label.as_str())];
    let new = [
        ("status.ts", grown.as_str()),
        order,
        barrel,
        ("label.ts", label.as_str()),
    ];
    assert_eq!(found("barrel", &old, &new).0, ["label.ts:7"]);
}

#[test]
fn a_fallback_label_is_not_a_warning() {
    let of = |case, fallback| union(case, &SHARED.replace("return '';", fallback));
    assert_eq!(of("unknown", "return 'Unknown';"), ["label.ts:6"]);
    assert_eq!(of("property", "return order.warnings;"), ["label.ts:6"]);
    assert_eq!(of("generic", "return titleCase(order.status);"), NONE);
    assert_eq!(of("absurd", "return absurd(order.status);"), NONE);
}

/// The switch of `JAVA`, over something else.
fn java_over(case: &str, import: &str, parameter: &str, value: &str) -> Vec<String> {
    let switch = JAVA
        .replace("package a;", &format!("package b; {import}"))
        .replace("Order order", parameter)
        .replace("order.getStatus()", value);
    java(case, &switch).0
}

#[test]
fn a_java_value_is_followed_to_its_declaration() {
    let ours = ["a/Labels.java:7"];
    assert_eq!(
        java_over("getter", "import a.Order;", "Order order", "order.getStatus()"),
        ours
    );
    assert_eq!(
        java_over("parameter", "import a.Status;", "Status status", "status"),
        ours
    );
    assert_eq!(java_over("wildcard", "import a.*;", "Status status", "status"), ours);
    assert_eq!(
        java_over("parsed", "import a.Status;", "String text", "Status.valueOf(text)"),
        ours
    );
    assert_eq!(
        java_over(
            "library-getter",
            "import com.lib.Ticket;",
            "Ticket ticket",
            "ticket.getStatus()"
        ),
        NONE
    );
    assert_eq!(
        java_over("library-enum", "import com.lib.Status;", "Status status", "status"),
        NONE
    );
    assert_eq!(
        java_over("unknown-owner", "", "Ticket ticket", "ticket.getStatus()"),
        NONE
    );
}

#[test]
fn a_java_column_counts_characters() {
    let line = "package a;\nclass Labels { int f(Status s) { /* é€😀 */ return switch (s) { case OPEN, PAID -> 1; \
                default -> 0; }; } }\n";
    let (places, _, column) = java("columns", line);
    assert_eq!((places, column), (vec!["a/Labels.java:2".to_string()], 87));
}

#[test]
fn of_two_types_with_the_same_members_only_the_declared_one_counts() {
    let both = "export type Kind = 'open' | 'paid';\nexport type Status = 'open' | 'paid';\n";
    let order = (
        "order.ts",
        "import type { Status } from './status';\nexport interface Order { status: Status }\n",
    );
    let grown = both.replace("'paid'", "'paid' | 'held'");
    let old = [("status.ts", both), order, ("label.ts", SHARED)];
    let new = [("status.ts", grown.as_str()), order, ("label.ts", SHARED)];
    let (places, message, _) = found("two", &old, &new);
    assert_eq!(places, ["label.ts:6"]);
    assert!(message.contains("to `Status`"), "{message}");
}
