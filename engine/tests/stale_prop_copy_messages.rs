//! What a finding of `stale-prop-copy` says, where it points and what it is known by when the code around it moves.
mod stale_copy;

use serde_json::Value;
use stale_copy::findings;

const LIST: &str = "--- list.tsx
import { useState } from 'react';
import { Form } from './form';
export function List({ users }) {
  const [picked, setPicked] = useState(users[0]);
  return <div>{users.map((user) => <a key={user.id} onClick={() => setPicked(user)} />)}<Form user={picked} /></div>;
}
";
const HOOK_FORM: &str = "--- form.tsx
import { useForm } from 'react-hook-form';
export function Form({ user }) {
  const { register } = useForm({ defaultValues: { name: user.name } });
  return <input {...register('name')} />;
}
";

/// The only finding of a case.
fn only(files: &str) -> Value {
    let mut found = findings(&format!("=== only\n{files}"), "only");
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

fn assert_says(finding: &Value, parts: &[&str]) {
    let message = finding["message"].as_str().expect("message");
    for part in parts {
        assert!(message.contains(part), "`{part}` is missing from: {message}");
    }
}

#[test]
fn a_finding_points_at_the_start_of_the_element() {
    let found = only(LIST);
    assert_eq!((found["line"].as_u64(), found["column"].as_u64()), (Some(5), Some(89)));
}

#[test]
fn it_names_the_child_the_prop_the_copy_and_what_picks_the_next_record() {
    assert_says(
        &only(LIST),
        &[
            "`Form` keeps the first `user` it gets",
            "`name`",
            "`setPicked`",
            "`key`",
        ],
    );
}

#[test]
fn it_spells_the_key_out_when_the_rows_show_which_field_tells_the_records_apart() {
    assert_says(&only(LIST), &["`key={picked.id}`"]);
    let slug = LIST.replace("key={user.id}", "key={user.slug}");
    assert_says(&only(&slug), &["`key={picked.slug}`"]);
    let empty = LIST.replace("useState(users[0])", "useState(null)");
    assert_says(&only(&empty), &["`key={picked?.id}`"]);
}

#[test]
fn a_key_that_never_changes_is_named_as_the_cause() {
    let found = only(&LIST.replace("<Form user", "<Form key=\"form\" user"));
    assert_says(&found, &["`key=\"form\"`", "never changes", "`key={picked.id}`"]);
}

#[test]
fn a_child_that_hands_the_record_on_names_the_component_that_copies_it() {
    let form = "--- form.tsx
import { useState } from 'react';
export const Form = ({ user }) => <section><Fields person={user} /></section>;
function Fields({ person }) {
  const [name, setName] = useState(person.name);
  return <input value={name} onChange={(e) => setName(e.target.value)} />;
}
";
    assert_says(
        &only(&format!("{form}{LIST}")),
        &["`Form` keeps the first `user` it gets", "`Fields`", "`name`"],
    );
}

#[test]
fn only_the_states_that_do_not_follow_are_listed() {
    let form = "--- form.tsx
import { useEffect, useState } from 'react';
export function Form({ user }) {
  const [first, setFirst] = useState(user.first);
  const [mail, setMail] = useState(user.mail);
  useEffect(() => setFirst(user.first), [user]);
  return <p onClick={() => { setFirst(''); setMail(''); }}>{first} {mail}</p>;
}
";
    let found = only(&format!("{form}{LIST}"));
    assert_says(&found, &["`mail`"]);
    assert!(!found["message"].as_str().expect("message").contains("`first`"));
}

#[test]
fn a_form_library_is_named_with_its_own_way_to_follow_the_record() {
    assert_says(
        &only(&format!("{HOOK_FORM}{LIST}")),
        &["`Form` keeps the first `user`", "`useForm`", "`values`"],
    );
    let formik = "--- form.tsx
import { Field, Formik } from 'formik';
export const Form = ({ user }) => <Formik initialValues={user}>{() => <Field name=\"name\" />}</Formik>;
";
    assert_says(&only(&format!("{formik}{LIST}")), &["`Formik`", "`enableReinitialize`"]);
}

#[test]
fn a_modal_that_keeps_its_content_is_named_with_the_option_that_drops_it() {
    let modal = LIST
        .replace("useState(users[0])", "useState(null)")
        .replace(
            "<Form user={picked} />",
            "<Modal open={!!picked} onCancel={close}><Form user={picked} /></Modal>",
        )
        .replace("import { Form }", "import { Modal } from 'antd';\nimport { Form }");
    assert_says(&only(&modal), &["`Modal`", "`destroyOnHidden`", "`key={picked?.id}`"]);
}

#[test]
fn a_form_that_no_key_can_renew_is_told_to_set_its_fields() {
    let list = "--- list.tsx
import { useState } from 'react';
import { Form } from 'antd';
export function List({ users }) {
  const [picked, setPicked] = useState(users[0]);
  const [form] = Form.useForm();
  const rows = users.map((user) => <a key={user.id} onClick={() => setPicked(user)} />);
  return <div>{rows}<Form form={form} initialValues={picked}><Fields /></Form></div>;
}
";
    let found = only(list);
    assert_says(&found, &["`Form` keeps the first `picked`", "`form.setFieldsValue`"]);
    assert!(!found["message"].as_str().expect("message").contains("key="));
}

#[test]
fn a_finding_is_known_by_the_child_and_its_prop_so_that_other_names_can_change() {
    let found = only(LIST);
    assert_eq!(found["data"]["subject"], "Form.user");
    let renamed = LIST
        .replace("setPicked", "setChosen")
        .replace("picked", "chosen")
        .replace("List", "People");
    let state = "--- form.tsx
import { useState } from 'react';
export function Form({ user }) {
  const [title, setTitle] = useState(user.name);
  return <input value={title} onChange={(e) => setTitle(e.target.value)} />;
}
";
    assert_eq!(only(&renamed)["data"], found["data"]);
    assert_eq!(only(&format!("{state}{LIST}"))["data"], found["data"]);
}

#[test]
fn a_copy_in_the_component_that_picks_is_known_by_what_copies_and_the_state() {
    let list = "--- list.tsx
import { useState } from 'react';
export function List({ users }) {
  const [picked, setPicked] = useState(users[0]);
  const [name, setName] = useState(picked.name);
  const rows = users.map((user) => <a key={user.id} onClick={() => setPicked(user)} />);
  return <div>{rows}<input value={name} onChange={(e) => setName(e.target.value)} /></div>;
}
";
    let found = only(list);
    assert_eq!((found["line"].as_u64(), found["column"].as_u64()), (Some(4), Some(27)));
    assert_eq!(found["data"]["subject"], "name.picked");
    assert_says(
        &found,
        &["`useState` keeps the first `picked`", "`name`", "`setPicked`"],
    );
}
