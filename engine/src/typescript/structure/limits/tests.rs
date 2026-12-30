use super::classes::measures::{Measure, measures};
use super::stories::components::{Component, components};
use crate::typescript::structure::shape::Shape;
use crate::typescript::tree::Tree;
use crate::typescript::with_parsed;

fn read<Found>(path: &str, text: &str, find: impl FnOnce(&Shape) -> Found) -> Found {
    with_parsed(path, text, |parsed| {
        let tree = Tree::of(parsed.program);
        find(&Shape {
            file: parsed,
            tree: &tree,
        })
    })
}

fn measured(text: &str) -> Vec<Measure> {
    read("a.ts", text, measures)
}

/// The names of the components, `-` for a default export without one.
fn names(path: &str, text: &str) -> String {
    let names = read(path, text, components).into_iter().map(|component| component.name);
    names
        .map(|name| name.unwrap_or_else(|| "-".to_string()))
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn counts_the_parameters_of_a_constructor_that_are_fields() {
    let fields = ["public", "protected", "private", "readonly", "override", ""]
        .map(|modifier| measured(&format!("class A {{ constructor({modifier} a: string) {{}} }}"))[0].fields);
    assert_eq!(fields, [1, 1, 1, 1, 1, 0]);
}

#[test]
fn names_a_class_by_itself_or_its_variable() {
    let classes = measured("const Held = class {};\nregister(class {});\nconst { a } = class {};\nclass Own {}\n");
    let named: Vec<_> = (classes.iter())
        .map(|class| (class.name.as_deref(), class.line))
        .collect();
    assert_eq!(named, [(Some("Held"), 1), (None, 2), (None, 3), (Some("Own"), 4)]);
}

#[test]
fn leaves_out_the_methods_that_only_hand_a_call_on() {
    let cases = [
        ("constructor(private inner: Client) {} run() { this.inner.run(); }", 0),
        ("inner: Client; run() { return this.inner.run(); }", 0),
        ("inner: { run(): void }; run() { this.inner.run(); }", 1),
        ("inner = make(); run() { this.inner.run(); }", 1),
        ("run() { this.inner.run(); }", 1),
        ("inner: Client; run() { other.inner.run(); }", 1),
        ("inner: Client; run(a: string) { this.inner.run(); }", 1),
        ("inner: Client; run() { this.inner.stop(); }", 1),
        ("inner: Client; run() { run(); }", 1),
        ("inner: Client; run() { throw this.inner.run(); }", 1),
        ("inner: Client; run() { return this.inner; }", 1),
        ("inner: Client; abstract run(): void;", 1),
    ];
    for (body, methods) in cases {
        let text = format!("abstract class A implements Client {{ {body} }}");
        assert_eq!(measured(&text)[0].methods, methods, "{body}");
    }
}

#[test]
fn follows_only_a_base_that_is_a_name() {
    let bases = ["mix(B)", "space.B", "B"].map(|base| {
        let class = measured(&format!("class A extends {base} {{}}")).remove(0);
        (class.extends, class.base)
    });
    assert_eq!(
        bases,
        [
            (true, None),
            (true, Some("space.B".to_string())),
            (true, Some("B".to_string()))
        ]
    );
}

#[test]
fn finds_the_components_that_a_file_exports() {
    let cases = [
        ("export function Card() { return <div />; }", "Card"),
        ("export const Card = () => <div />;", "Card"),
        ("export const Card = function () { return <div />; };", "Card"),
        ("export const Card = () => (<><b /></>);", "Card"),
        ("export const Card = ({ a }) => a ? <b /> : null;", "Card"),
        ("export const Card = ({ a }) => a && <b />;", "Card"),
        (
            "export function Card({ a }) { if (a) { return null; } return <b />; }",
            "Card",
        ),
        ("export const Card = memo(() => <div />);", "Card"),
        (
            "export const Card = React.forwardRef((props, ref) => <div ref={ref} />);",
            "Card",
        ),
        ("export const Card = memo(forwardRef(Inner));", "Card"),
        (
            "export class Card extends React.Component { render() { return <b />; } }",
            "Card",
        ),
        (
            "export class Card extends PureComponent { render() { return <b />; } }",
            "Card",
        ),
        ("function Card() { return <b />; }\nexport { Card };", "Card"),
        ("function Card() { return <b />; }\nexport default Card;", "Card"),
        ("const Card = () => <b />;\nexport default memo(Card);", "Card"),
        ("export default function Card() { return <b />; }", "Card"),
        ("export default () => <b />;", "-"),
        ("export default memo(() => <b />);", "-"),
        (
            "const A = () => <a />;\nconst B = () => <b />;\nexport { B, A };",
            "A B",
        ),
        ("export const ICONS = { a: <svg />, b: <svg /> };", ""),
        ("export const Icons = [<a />, <b />];", ""),
        ("export const Element = <div />;", ""),
        ("export const ROUTES = { home: () => <Home /> };", ""),
        ("export function renderRow() { return <tr />; }", ""),
        ("export const Format = (value) => value.toFixed(2);", ""),
        ("export function Parse() { return () => <div />; }", ""),
        ("export class Store { render() { return <b />; } }", ""),
        ("function Card() { return <b />; }", ""),
        ("export type Card = { a: 1 };", ""),
        ("export { Card } from \"./card\";", ""),
        ("export let Card;", ""),
        ("export function Card(): void;", ""),
        ("export default Missing;", ""),
    ];
    for (text, expected) in cases {
        assert_eq!(names("src/widget.tsx", text), expected, "{text}");
    }
}

#[test]
fn finds_components_in_files_of_javascript() {
    for path in ["src/card.jsx", "src/card.js", "src/card.mjs"] {
        assert_eq!(names(path, "export const Card = () => <div />;"), "Card", "{path}");
    }
    assert_eq!(names("src/widget.ts", "export function Card() { return 1; }"), "");
}

#[test]
fn says_where_a_component_is_declared() {
    let text = "import { memo } from \"react\";\nexport const Card = () => <div />;\n\
                function Row() { return <tr />; }\nexport { Row };\nexport default memo(() => <b />);";
    let component = |name: Option<&str>, line| Component {
        name: name.map(String::from),
        line,
    };
    let expected = [
        component(Some("Card"), 2),
        component(Some("Row"), 3),
        component(None, 5),
    ];
    assert_eq!(read("src/card.tsx", text, components), expected);
}
