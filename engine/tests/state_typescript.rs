mod state_support;

use serde_json::json;
use state_support::{Owners, owners};

fn typescript(source: &str) -> Owners {
    owners("typescript", "a.tsx", source)
}

#[test]
fn a_class_field_is_open_when_an_unlisted_write_may_exist() {
    let found = typescript(
        "class A {
           shown = 1;
           private kept = 1;
           #hidden = 2;
           constructor(private readonly given: number, public other: number) {}
         }
         class B { private keyed = 1; set(key: string, v: number) { this[key] = v; } }
         class C { private silent?: number; read() { return this.silent; } }",
    );
    assert_eq!(found.field("A", "shown")["open"], "visible");
    assert_eq!(found.field("A", "other")["open"], "visible");
    assert_eq!(found.field("A", "kept")["open"], json!(null));
    assert_eq!(found.field("A", "#hidden")["open"], json!(null));
    assert_eq!(found.field("A", "given")["open"], json!(null));
    assert_eq!(found.field("B", "keyed")["open"], "reflective");
    assert_eq!(found.field("C", "silent")["open"], "never-written");
}

#[test]
fn state_setters_are_writes_grouped_by_path() {
    let found = typescript(
        "function Panel() {
           const [loading, setLoading] = useState(false);
           const [failed, setFailed] = useState(false);
           async function load() {
             setLoading(true);
             try { await fetchIt(); setFailed(false); } catch { setFailed(true); }
             setLoading(false);
           }
           return <button onClick={load} disabled={loading}>{failed}</button>;
         }",
    );
    let groups = found.groups("Panel", "load");
    assert!(groups.contains(&"suspend: loading=true".to_string()), "{groups:?}");
    assert!(
        groups.contains(&"return: failed=false loading=false".to_string()),
        "{groups:?}"
    );
    assert!(
        groups.contains(&"return: failed=true loading=false".to_string()),
        "{groups:?}"
    );
    assert_eq!(found.field("Panel", "loading")["open"], json!(null));
    assert_eq!(found.field("Panel", "loading")["initial"], json!({"class": "false"}));
}

#[test]
fn a_setter_handed_on_opens_the_state() {
    let found = typescript(
        "const Form = memo(() => {
           const [value, setValue] = useState('');
           const [items, setItems] = useState<string[]>([]);
           const add = (next: string[]) => { setItems(next); send(items); };
           return <Input value={value} onChange={setValue} />;
         });",
    );
    assert_eq!(found.field("Form", "value")["open"], "passed-on");
    assert_eq!(found.field("Form", "items")["open"], json!(null));
    assert_eq!(found.field("Form", "items")["shared"], true);
    assert_eq!(found.method("Form", "add")["deferred"], true);
}

#[test]
fn values_checks_and_changes_in_place_are_recorded() {
    let found = typescript(
        "class A {
           private items: string[] = [];
           private count = 0;
           private status = Status.Pending;
           select(next: string[]) { this.items = [...next]; this.count = next.length; }
           pay() { if (this.status !== Status.Pending) throw new Error(); this.status = Status.Paid; }
           add(item: string) { this.items.push(item); }
         }",
    );
    let next = json!({"origin": "name", "name": "next"});
    let writes = found.writes("A", "items");
    assert_eq!(
        writes[1]["value"],
        json!({"class": "derived", "from": next, "how": {"as": "copy"}})
    );
    assert_eq!(writes[2]["value"], json!({"class": "changed", "by": "push"}));
    assert_eq!(found.writes("A", "count")[1]["value"]["how"], json!({"as": "length"}));
    let paid = &found.writes("A", "status")[1];
    assert_eq!(paid["value"], json!({"class": "constant", "text": "Status.Paid"}));
    assert_eq!(paid["checks"][0]["operator"], "==");
    assert_eq!(
        paid["checks"][0]["other"],
        json!({"class": "constant", "text": "Status.Pending"})
    );
}

#[test]
fn a_catch_is_reached_when_only_an_await_can_fail() {
    let found = typescript(
        "class A {
           private failed = false;
           async load(ref: Ref) { try { await ref.api; } catch { this.failed = true; } }
         }",
    );
    assert_eq!(found.writes("A", "failed").len(), 2);
}
