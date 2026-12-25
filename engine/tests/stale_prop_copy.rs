mod project_check;

use project_check::{assert_cases, reported};

const HEAD: &str = "import { useState, useEffect, useMemo, useRef } from 'react';\n";
const FORM: &str = "import { useState } from 'react';
export function Form({ user, onSave }: Props) {
  const [name, setName] = useState(user.name);
  return <input value={name} onChange={(event) => setName(event.target.value)} />;
}
";
const LIST: &str = "import { useState } from 'react';
import { Form } from './form';
export function List({ users }) {
  const [picked, setPicked] = useState(users[0]);
  return <div>
    {users.map((user) => <button key={user.id} onClick={() => setPicked(user)}>{user.name}</button>)}
    <Form user={picked} />
  </div>;
}
";

fn found(case: &str, child: &str, parent: &str) -> Vec<String> {
    reported("stale-prop-copy", case, &[("form.tsx", child), ("list.tsx", parent)])
}

/// The form with other code for its state.
fn child(case: &str, state: &str) -> Vec<String> {
    found(
        case,
        &FORM.replace("  const [name, setName] = useState(user.name);\n", state),
        LIST,
    )
}

/// The list with another line for the form.
fn parent(case: &str, form: &str) -> Vec<String> {
    found(case, FORM, &LIST.replace("<Form user={picked} />", form))
}

#[test]
fn a_form_that_stays_while_the_picked_user_changes_is_reported() {
    assert_eq!(found("plain", FORM, LIST), ["list.tsx:7 Form user name setPicked"]);
}

#[test]
fn other_ways_to_fill_the_state_are_reported() {
    let states = [
        ("chain", "useState(user?.name ?? '')"),
        ("lazy", "useState(() => user.name)"),
        ("object", "useState({ first: user.first, last: user.last })"),
        ("choice", "useState(user ? user.name : '')"),
        ("spread", "useState({ ...user })"),
        ("text", "useState(String(user.age))"),
    ];
    for (case, state) in states {
        let state = format!("  const [name, setName] = {state};\n");
        assert_eq!(child(case, &state), ["list.tsx:7 Form user name setPicked"], "{case}");
    }
}

#[test]
fn a_state_that_follows_the_prop_is_fine() {
    let copy = "  const [name, setName] = useState(user.name);\n";
    let follows = [
        ("effect", "  useEffect(() => { setName(user.name); }, [user]);\n"),
        (
            "helper",
            "  const reset = () => setName(user.name);\n  useEffect(reset, [user]);\n",
        ),
        ("render", "  if (user.name !== name) setName(user.name);\n"),
        ("handler", "  const undo = () => setName(user.name);\n"),
        ("hook", "  useSync(user, setName);\n"),
    ];
    for (case, follow) in follows {
        assert!(child(case, &format!("{copy}{follow}")).is_empty(), "{case}");
    }
}

#[test]
fn a_starting_value_or_a_look_is_fine() {
    let seed = FORM
        .replace("user, onSave", "initialUser")
        .replace("user.name", "initialUser.name");
    assert!(found("seed", &seed, &LIST.replace("<Form user", "<Form initialUser")).is_empty());
    assert!(child("look", "  const [expanded, setExpanded] = useState(user.expanded);\n").is_empty());
    let tested = "  const [name, setName] = useState(user.name);\n  if (name) return null;\n";
    let unread = FORM
        .replace("  const [name, setName] = useState(user.name);\n", tested)
        .replace("{name}", "{1}");
    assert!(found("unread", &unread, LIST).is_empty());
}

#[test]
fn a_form_that_is_made_again_is_fine() {
    let forms = [
        ("key", "<Form key={picked.id} user={picked} />"),
        ("outer", "<section key={picked.id}><Form user={picked} /></section>"),
        ("ref", "<Form ref={form} user={picked} />"),
        ("tab", "<Tabs><Form user={picked} /></Tabs>"),
        ("list", "{[1].map(() => <Form user={picked} />)}"),
    ];
    for (case, form) in forms {
        assert!(parent(case, form).is_empty(), "{case}");
    }
}

#[test]
fn a_form_shown_only_while_one_is_picked_is_reported_when_another_can_be_picked_beside_it() {
    assert_eq!(
        parent("beside", "{picked && <Form user={picked} />}"),
        ["list.tsx:7 Form user name setPicked"]
    );
    let instead = LIST.replace(
        "return <div>",
        "if (picked) return <Form user={picked} />;\n  return <div>",
    );
    assert!(found("instead", FORM, &instead.replace("    <Form user={picked} />\n", "")).is_empty());
    let other = "{open && <Form user={picked} />}";
    let opened = LIST.replace(
        "  return <div>",
        "  const [open, setOpen] = useState(false);\n  return <div>",
    );
    assert!(found("other", FORM, &opened.replace("<Form user={picked} />", other)).is_empty());
}

#[test]
fn a_dialog_over_the_page_is_reported_only_when_it_stays_mounted() {
    let dialog = FORM
        .replace("<input", "<Dialog open><input")
        .replace("/>;", "/></Dialog>;");
    assert_eq!(found("mounted", &dialog, LIST), ["list.tsx:7 Form user name setPicked"]);
    let shown = LIST.replace("<Form user={picked} />", "{picked && <Form user={picked} />}");
    assert!(found("covers", &dialog, &shown).is_empty());
    let button = FORM
        .replace("<input", "<><button /><Dialog open><input")
        .replace("/>;", "/></Dialog></>;");
    assert_eq!(
        found("button", &button, &shown),
        ["list.tsx:7 Form user name setPicked"]
    );
}

#[test]
fn a_state_that_is_only_emptied_or_never_swapped_is_fine() {
    let calls = [
        ("emptied", "setPicked(null)"),
        ("same", "setPicked({ ...picked, seen: true })"),
        ("none", "log(user)"),
    ];
    for (case, call) in calls {
        assert!(
            found(case, FORM, &LIST.replace("setPicked(user)", call)).is_empty(),
            "{case}"
        );
    }
}

#[test]
fn children_that_keep_the_first_entry_are_reported() {
    assert_cases(
        "stale-prop-copy",
        "f.tsx",
        HEAD,
        include_str!("project_check/cases/stale-reported.txt"),
    );
}

#[test]
fn state_that_follows_or_does_not_show_the_entry_is_fine() {
    assert_cases(
        "stale-prop-copy",
        "f.tsx",
        HEAD,
        include_str!("project_check/cases/stale-followed.txt"),
    );
}

#[test]
fn children_that_are_gone_when_another_entry_is_picked_are_fine() {
    assert_cases(
        "stale-prop-copy",
        "f.tsx",
        HEAD,
        include_str!("project_check/cases/stale-hidden.txt"),
    );
}

#[test]
fn children_over_the_page_or_in_a_switch_are_fine() {
    assert_cases(
        "stale-prop-copy",
        "f.tsx",
        HEAD,
        include_str!("project_check/cases/stale-covered.txt"),
    );
}

#[test]
fn a_long_chain_of_choices_is_read() {
    let chain = "a || ".repeat(4000);
    let shown = format!("{{({chain}picked) && <Form user={{picked}} />}}");
    assert_eq!(parent("deep", &shown), ["list.tsx:7 Form user name setPicked"]);
}
