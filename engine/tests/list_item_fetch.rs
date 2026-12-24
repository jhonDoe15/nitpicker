use std::path::PathBuf;
use std::process::Command;

const ASKS: &str = "  useQuery({ queryKey: ['customer', id], queryFn: () => getCustomer(id) });";
const LIST: &str = "import { useQuery } from '@tanstack/react-query';
import { listOrders } from './api';
import { OrderRow } from './row';
export function OrderList() {
  const { data: orders = [] } = useQuery({ queryKey: ['orders'], queryFn: listOrders });
  return <ul>{orders.map((order) => <OrderRow key={order.id} order={order} />)}</ul>;
}
";
const ROW: &str = "import { memo, useState } from 'react';
import { Customer } from './customer';
export const OrderRow = memo(function Row({ order }) {
  return <li><Customer id={order.customerId} /></li>;
});
";
const CUSTOMER: &str = "import { useCustomer } from './hooks';
export function Customer({ id }) {
  const { data } = useCustomer(id);
  return <b>{data?.name}</b>;
}
";
const HOOKS: &str = "import { useQuery } from '@tanstack/react-query';
import { customerOptions } from './api';
export function useCustomer(id) {
  return useQuery(customerOptions(id));
}
";
const API: &str = "export const listOrders = () => fetch('/api/orders').then((r) => r.json());
export const getCustomer = (id) => fetch(`/api/customers/${id}`).then((r) => r.json());
export const customerOptions = (id) => ({ queryKey: ['customer', id], queryFn: () => getCustomer(id) });
";

fn reported(name: &str, changed: &[(&str, &str)]) -> Vec<(String, u64)> {
    let root: PathBuf = std::env::temp_dir().join(format!("np-list-item-fetch-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("folder");
    let mut files = vec![
        ("list.tsx", LIST),
        ("row.tsx", ROW),
        ("customer.tsx", CUSTOMER),
        ("hooks.ts", HOOKS),
        ("api.ts", API),
    ];
    for (file, text) in changed {
        files.retain(|(known, _)| known != file);
        files.push((file, text));
    }
    for (file, text) in &files {
        std::fs::write(root.join(file), text).expect("fixture");
    }
    let names: Vec<&str> = files.iter().map(|(file, _)| *file).collect();
    std::fs::write(root.join("files.txt"), names.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["list-item-fetch", "--project"])
        .arg(&root)
        .arg("--files")
        .arg(root.join("files.txt"))
        .arg("--out")
        .arg(root.join("out.json"))
        .status()
        .expect("engine");
    assert!(status.success());
    let text = std::fs::read_to_string(root.join("out.json")).expect("report");
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(report["handBacks"], serde_json::json!([]));
    let _ = std::fs::remove_dir_all(&root);
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|it| (it["file"].as_str().expect("file").to_string(), it["line"].as_u64().expect("line")))
        .collect()
}

fn silent(name: &str, file: &str, text: &str) {
    assert_eq!(reported(name, &[(file, text)]), [], "{name}");
}

fn customer(body: &str) -> String {
    format!(
        "import {{ useQuery }} from '@tanstack/react-query';
import {{ getCustomer }} from './api';
export function Customer({{ id }}) {{
{body}
}}
"
    )
}

#[test]
fn a_row_that_fetches_through_components_hooks_and_builders_is_reported_at_the_list() {
    assert_eq!(reported("chain", &[]), [("list.tsx".to_string(), 6)]);
}

#[test]
fn a_direct_query_and_a_list_from_props_are_reported() {
    let direct = customer(&format!("{ASKS}\n  return null;"));
    assert_eq!(reported("direct", &[("customer.tsx", &direct)]).len(), 1);
    let props = "import { OrderRow } from './row';
export const OrderList = ({ orders }) => orders.map((order) => <OrderRow key={order.id} order={order} />);
";
    assert_eq!(reported("props", &[("list.tsx", props)]).len(), 1);
}

#[test]
fn rows_that_share_one_request_are_left_alone() {
    let shared = customer(&ASKS.replace("'customer', id", "'all'").replace("(id)", "('all')"));
    silent("shared-key", "customer.tsx", &shared);
    let kind = ROW.replace("order.customerId", "order.status");
    silent("few-values", "row.tsx", &kind);
    let selected = customer(
        "  const { data } = useQuery({
    queryKey: ['all'], select: (all) => all[id], queryFn: getCustomer });\n  return data;",
    );
    silent("selected", "customer.tsx", &selected);
}

#[test]
fn lists_written_in_the_code_or_cut_short_are_left_alone() {
    let written = "import { OrderRow } from './row';
const ORDERS = [{ id: 1 }, { id: 2 }];
export const OrderList = () => ORDERS.map((order) => <OrderRow key={order.id} order={order} />);
";
    silent("constant", "list.tsx", written);
    let cut = LIST.replace("orders.map", "orders.slice(0, 3).map");
    silent("cut", "list.tsx", &cut);
}

#[test]
fn rows_that_wait_for_the_reader_are_left_alone() {
    let waits = customer(
        "  const [open] = useState(false);
  useQuery({ queryKey: ['customer', id], queryFn: () => getCustomer(id), enabled: open });\n  return null;",
    );
    silent("enabled", "customer.tsx", &waits);
    let collapsed = ROW.replace(
        "  return <li><Customer id={order.customerId} /></li>;",
        "  const [open] = useState(false);\n  return <li>{open && <Customer id={order.customerId} />}</li>;",
    );
    silent("collapsed", "row.tsx", &collapsed);
    let early = ROW.replace(
        "  return <li>",
        "  const [open] = useState(false);\n  if (!open) return null;\n  return <li>",
    );
    silent("early-return", "row.tsx", &early);
    let element = "<Customer id={order.customerId} />";
    let hover = ROW.replace(&format!("<li>{element}</li>"), &format!("<Card body={{{element}}} />"));
    silent("attribute", "row.tsx", &hover);
    let dialog = ROW.replace("<li>", "<Dialog>").replace("</li>", "</Dialog>");
    silent("dialog", "row.tsx", &dialog);
}

#[test]
fn a_context_that_may_answer_instead_is_left_alone() {
    let fallback = CUSTOMER.replace(
        "  const { data } = useCustomer(id);",
        "  const batch = useContext(Batch);\n  const { data } = useCustomer(batch ? undefined : id);",
    );
    silent("fallback", "customer.tsx", &fallback);
}

#[test]
fn a_filled_cache_batching_and_services_of_others_are_left_alone() {
    let filled = customer(
        &ASKS.replace("(id) });", "(id),\n    initialData: undefined });"),
    );
    silent("initial-data", "customer.tsx", &filled);
    let seeding = "  orders.forEach((o) => client.setQueryData(['customer', o.id], o));\n  return <ul>";
    let seeded = LIST.replace("  return <ul>", seeding);
    silent("seeded-cache", "list.tsx", &seeded);
    let remote = API.replace("`/api/customers/${id}`", "`https://api.example.com/customers/${id}`");
    silent("third-party", "api.ts", &remote);
    let computed = API.replace("fetch(`/api/customers/${id}`).then((r) => r.json())", "hash(id)");
    silent("local-work", "api.ts", &computed);
    let batched = format!("import DataLoader from 'dataloader';\n{API}");
    silent("dataloader", "api.ts", &batched);
    let rpc = customer("  trpc.customer.byId.useQuery({ id });\n  return null;");
    silent("rpc-batch-link", "customer.tsx", &rpc);
}

#[test]
fn test_files_are_not_read() {
    let moved = [("list.tsx", "export {};\n"), ("list.test.tsx", LIST)];
    assert_eq!(reported("tests", &moved), []);
}
