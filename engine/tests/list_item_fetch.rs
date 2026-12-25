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
        .map(|it| {
            (
                it["file"].as_str().expect("file").to_string(),
                it["line"].as_u64().expect("line"),
            )
        })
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
    let filled = customer(&ASKS.replace("(id) });", "(id),\n    initialData: undefined });"));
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

fn row(body: &str) -> String {
    ROW.replace("  return <li><Customer id={order.customerId} /></li>;", body)
}

const ELEMENT: &str = "<Customer id={order.customerId} />";

#[test]
fn a_list_inside_a_hook_of_another_file_is_not_placed_in_this_one() {
    let hooks = "import { OrderRow } from './row';
export function useRows(orders) {
  return orders.map((order) => <OrderRow key={order.id} order={order} />);
}
";
    let list = "import { useRows } from './rows';
export const OrderList = ({ orders }) => <ul>{useRows(orders)}</ul>;
";
    let found = reported("hook-list", &[("rows.tsx", hooks), ("list.tsx", list)]);
    assert_eq!(found, [("rows.tsx".to_string(), 3)]);
}

#[test]
fn a_query_that_is_off_for_every_row_is_left_alone() {
    let off = customer(&ASKS.replace("(id) });", "(id), enabled: false });"));
    silent("enabled-false", "customer.tsx", &off);
    let by_default =
        customer(&ASKS.replace("(id) });", "(id), enabled: live });")).replace("{ id }", "{ id, live = false }");
    silent("enabled-default", "customer.tsx", &by_default);
    let spread = customer(&ASKS.replace("(id) });", "(id), ...options });"))
        .replace("  useQuery", "  const options = useSettings();\n  useQuery");
    silent("spread", "customer.tsx", &spread);
    let built = API.replace(
        "queryFn: () => getCustomer(id) });",
        "queryFn: () => getCustomer(id), enabled: false });",
    );
    silent("builder", "api.ts", &built);
    let keyed = customer("  useSWR(`/api/customers/${id}`, null);\n  return null;").replace(
        "import { useQuery } from '@tanstack/react-query';",
        "import useSWR from 'swr';",
    );
    silent("null-fetcher", "customer.tsx", &keyed);
}

#[test]
fn a_cut_or_written_list_kept_in_a_name_is_left_alone() {
    let cut = LIST.replace(
        "  return <ul>{orders.map",
        "  const top = orders.slice(0, 3);\n  return <ul>{top.map",
    );
    silent("cut-name", "list.tsx", &cut);
    let tabs = "import { OrderRow } from './row';
export function OrderList({ t }) {
  const tabs = [{ id: 'open', label: t('open') }];
  return tabs.map((tab) => <OrderRow key={tab.id} order={tab} />);
}
";
    silent("written-local", "list.tsx", tabs);
}

#[test]
fn a_hook_that_fills_the_cache_keeps_its_list_quiet() {
    let data = "import { useQuery, useQueryClient } from '@tanstack/react-query';
export function useOrders() {
  const client = useQueryClient();
  return useQuery({ queryKey: ['orders'], queryFn: async () => {
    const orders = await fetch('/api/orders').then((r) => r.json());
    orders.forEach((o) => client.setQueryData(['customer', o.customerId], o.customer));
    return orders;
  } });
}
";
    let list = "import { useOrders } from './data';
import { OrderRow } from './row';
export function OrderList() {
  const { data: orders = [] } = useOrders();
  return <ul>{orders.map((order) => <OrderRow key={order.id} order={order} />)}</ul>;
}
";
    assert_eq!(reported("seeded-hook", &[("data.ts", data), ("list.tsx", list)]), []);
}

#[test]
fn a_server_of_others_named_by_a_constant_is_left_alone() {
    let local = API.replace("fetch(`/api/customers/${id}`)", "fetch(`${BASE}/customers/${id}`)");
    let local = format!("const BASE = 'https://api.example.com';\n{local}");
    silent("local-base", "api.ts", &local);
    let imported = local.replace(
        "const BASE = 'https://api.example.com';",
        "import { BASE } from './base';",
    );
    let base = "export const BASE = 'https://api.example.com';\n";
    assert_eq!(
        reported("imported-base", &[("api.ts", &imported), ("base.ts", base)]),
        []
    );
}

#[test]
fn a_slash_that_asks_for_nothing_is_no_evidence() {
    let local = customer(
        "  useQuery({ queryKey: ['digest', id], queryFn: () => digest(id.split('/')[0]),
    onError: () => router.push('/login') });\n  return null;",
    );
    silent("slashes", "customer.tsx", &local);
}

#[test]
fn a_wrapper_or_guard_that_may_show_nothing_is_left_alone() {
    let item = format!("<li>{ELEMENT}</li>");
    for name in ["Tabs.Panel", "Transition", "SelectContent", "Activity"] {
        let wrapped = ROW.replace(&item, &format!("<{name}>{ELEMENT}</{name}>"));
        silent("wrapper", "row.tsx", &wrapped);
    }
    let either = row(&format!(
        "  const [open] = useState(false);\n  return <li>{{!open || {ELEMENT}}}</li>;"
    ));
    silent("either", "row.tsx", &either);
    let switched = row(&format!(
        "  const [mode] = useState('a');\n  switch (mode) {{ case 'a': return null; }}\n  return <li>{ELEMENT}</li>;"
    ));
    silent("switch", "row.tsx", &switched);
    let other = row(&format!(
        "  const [open] = useState(false);
  if (open) {{ track(); }} else {{ return null; }}\n  return <li>{ELEMENT}</li>;"
    ));
    silent("else", "row.tsx", &other);
    let holder = "export function Holder({ children, ...rest }) {
  const [open] = useState(false);
  return <div {...rest}>{open && children}</div>;
}
";
    let inside = ROW.replace(&item, &format!("<Holder>{ELEMENT}</Holder>"));
    let held = format!("import {{ Holder }} from './holder';\n{inside}");
    assert_eq!(reported("holder", &[("holder.tsx", holder), ("row.tsx", &held)]), []);
}

#[test]
fn names_that_only_contain_a_wrapper_word_are_reported() {
    for name in ["OrderDetailRow", "FeatureCard", "Aggregate"] {
        let wrapped = ROW
            .replace("<li>", &format!("<{name}>"))
            .replace("</li>", &format!("</{name}>"));
        assert_eq!(reported("word", &[("row.tsx", &wrapped)]).len(), 1, "{name}");
    }
}

#[test]
fn optional_chains_async_functions_and_default_exports_are_read() {
    let chained = "import { OrderRow } from './row';
export default ({ data }) => data?.items.map((order) => <OrderRow key={order.id} order={order} />);
";
    assert_eq!(reported("chained", &[("list.tsx", chained)]).len(), 1);
    let waited = API.replace("(id) => fetch(`", "async (id) => fetch(`");
    assert_eq!(reported("async", &[("api.ts", &waited)]).len(), 1);
}

#[test]
fn the_part_of_the_item_that_tells_rows_apart_is_the_one_followed() {
    let two = ASKS.replace("'customer', id", "'customer', kind, id");
    let asks = two.replace("getCustomer(id)", "getCustomer(kind, id)");
    let keyed = customer(&asks).replace("{ id }", "{ kind, id }");
    let typed = ROW.replace("id={order.customerId}", "kind={order.type} id={order.customerId}");
    assert_eq!(
        reported("two-parts", &[("customer.tsx", &keyed), ("row.tsx", &typed)]).len(),
        1
    );
}

#[test]
fn many_components_that_call_each_other_are_read_once() {
    let chain: String = (0..40)
        .map(|n| {
            format!(
                "export const C{n} = ({{ id }}) => <p><C{m} id={{id}} /><C{m} id={{id}} /></p>;\n",
                m = n + 1
            )
        })
        .collect();
    let deep = format!("{chain}export const C40 = ({{ id }}) => <b>{{id}}</b>;\n");
    let list = "import { C0 } from './deep';
export const OrderList = ({ orders }) => orders.map((order) => <C0 key={order.id} id={order.id} />);
";
    assert_eq!(reported("deep", &[("deep.tsx", &deep), ("list.tsx", list)]), []);
}
