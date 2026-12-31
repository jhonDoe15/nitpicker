use super::masked;
use crate::engine::runner::parse_text;
use crate::engine::source::walk;
use crate::rust::Rust;

fn is_read(text: &str) -> bool {
    !parse_text(text, &Rust).expect("tree").root_node().has_error()
}

/// The texts of the nodes of a kind, from the text as written.
fn texts<'t>(text: &'t str, kind: &str) -> Vec<&'t str> {
    let tree = parse_text(text, &Rust).expect("tree");
    assert!(!tree.root_node().has_error(), "{text}");
    let mut found = Vec::new();
    walk(tree.root_node(), |node| {
        if node.kind() == kind {
            found.push(&text[node.byte_range()]);
        }
    });
    found
}

#[test]
fn valid_rust_the_grammar_rejects_is_read() {
    let sources = [
        "fn a() { let B { #[cfg(test)] x, y } = z; }",
        "fn a() { let B { x, #[cfg(feature = \"}\")] #[allow(unused)] y: _, .. } = z; }",
        "fn a() { match z { m::B { #[cfg(test)] x, .. } | m::C { x } => x, _ => 0 }; }",
        "fn a() { match z { B { #[cfg(test)] x, .. } if matches!(x, 1) => x, _ => 0 }; }",
        "fn a() { match z { B { #[cfg(test)] x, .. } if x > 1 && unsafe { g(x) } => x, _ => 0 }; }",
        "fn a() { if let Some((B { #[cfg(test)] x, .. }, _)) = z {} }",
        "fn a() { let A { b: B { #[cfg(test)] x } } = z; }",
        "fn a() { for B { #[cfg(test)] x, .. } in z {} }",
        "fn a(B { #[cfg(test)] x, .. }: B) {}",
        "fn a() { let f = |B { #[cfg(test)] x, .. }| 1; }",
        "fn a() { let f = |m::B::<F, Vec<P>> { x, y }| x; }",
        "fn a() { let m::B::<fn() -> P> { x, y } = z; }",
        "fn a() { let x = char::<_, E>('#')(i); }",
        "fn a() { let x = str![[r#\"b \" \"#]]; }",
        "fn a() -> impl A + for<'a> B<'a> {}",
        "fn a(x: Box<dyn 'static + Send + Fn()>) {}",
        "fn a<'a>(x: &'a (dyn 'a + Send)) -> impl 'a + Send {}",
        "fn a(x: Box<dyn 'a + 'b + Send>) {}",
        "struct A where T: B;",
        "pub struct A<T: C> where T: Fn(u8) -> [u8; 2];",
        "fn a() { let x = (b, #[expect(unused)] a.b()); }",
        "fn a() { f((b, #[allow(unused)] #[cfg(x)] c)); }",
        "fn a() { let x = &mut (b, #[cfg(x)] c); #[allow(y)] (b, #[cfg(x)] c); }",
        "fn a() { let f = |#[allow(unused)] #[cfg(x)] y: u8| y; }",
        "fn a() { let f = move |b: &Vec<u8>, #[cfg(x)] y: u8| y; }",
        "fn a(x: &(dyn A + for<'a, 'b> Fn(&'a P, &'b P) -> P)) {}",
        "fn a(#[files(\"x\")] #[case] p: P, #[case] #[b] q: Q) {}",
        "unsafe extern \"C\" { safe fn a(); pub safe static B: u8; unsafe static C: u8; }",
        "unsafe extern { safe fn a(); }",
        "type A = fn(#[a] #[b] u8);",
        "fn a<T: Fn() -> P, const N: usize>(#[a] #[b] p: T) {}",
    ];
    for source in sources {
        assert!(is_read(source), "{source}");
    }
}

#[test]
fn a_file_that_is_no_rust_stays_unread() {
    for source in [
        "fn a() { let B { #[cfg(test)] x, y } = ; }",
        "fn a() { let B { #[cfg(test)] x = z; }",
        "safe fn a() {}",
        "impl S { safe fn a() {} }",
    ] {
        assert!(!is_read(source), "{source}");
    }
}

#[test]
fn the_text_and_the_places_stay_those_of_the_file() {
    let source = "fn é() {\n    let B { #[cfg(\n        test)] x } = z;\n    char::<_, E>('é')(i);\n}\n";
    let masked = masked(source).expect("masks");
    assert_eq!(
        masked,
        "fn é() {\n    let B {       \n               x } = z;\n    cha_::<_, E>('é')(i);\n}\n"
    );
    assert_eq!(texts(source, "identifier"), ["é", "z", "char", "i"]);
    assert_eq!(texts(source, "shorthand_field_identifier"), ["x"]);
}

#[test]
fn what_the_grammar_reads_is_kept_beside_what_it_rejects() {
    let rejected = "fn r() { char::<E>(1); }\n";
    let kept = "#[derive(A)] struct S { #[b] x: u8 }\n#[c] fn f(#[d] p: P, #[e] q: Q) {\n    if v { #[f] g(); } if w {}\n    match m { #[g] S { x } => {} }\n    h(S { #[h] x, #[i] y: 1 });\n    E { #[j] x: 1 } == e;\n}\nfn t() { u((#[k] a, b), #[l] c); }\nstruct T(u8, #[m] u8);\n";
    let source = format!("{kept}{rejected}");
    let names: Vec<&str> = texts(&source, "attribute_item");
    assert_eq!(
        names,
        [
            "#[derive(A)]",
            "#[b]",
            "#[c]",
            "#[d]",
            "#[e]",
            "#[f]",
            "#[g]",
            "#[h]",
            "#[i]",
            "#[j]",
            "#[k]",
            "#[l]",
            "#[m]"
        ]
    );
    let first = "fn a(#[files(\"x\")] #[case] p: P) {}";
    assert_eq!(texts(first, "attribute_item"), ["#[files(\"x\")]"]);
}

#[test]
fn quotes_comments_and_loose_brackets_hide_nothing_and_match_nothing() {
    assert_eq!(
        masked("fn a() { \"char::<E>\"; r#\"str![1]\"#; b'{'; '}'; /* + for<'a> /* } */ */ } // char::<E>\n"),
        None
    );
    assert_eq!(masked("fn a() { char::<E>(1);"), None);
    assert_eq!(masked("fn a) { char::<E>(1); }"), None);
    assert_eq!(
        masked("fn a() { char::from(1); str::len(x); let y: &'static str = z; u8 != 1; }"),
        None
    );
    assert_eq!(masked("fn a() {}"), None);
}
