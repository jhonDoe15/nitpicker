use super::{Measure, Request, evidence};

fn found(measure: Measure, file: &str, text: &str) -> Vec<String> {
    let request = Request {
        file: file.to_string(),
        text: text.to_string(),
        measures: vec![measure],
    };
    evidence(&request).remove(&measure).unwrap_or_default()
}

fn helpers(text: &str) -> Vec<String> {
    found(Measure::AssertionHelpers, "src/a.test.ts", text)
}

fn in_test(statements: &str) -> String {
    format!("it('a', async () => {{\n  {statements}\n}});\n")
}

#[test]
fn a_test_without_an_assertion_uses_the_call_it_ends_with() {
    let cases = [
        ("run(); checkIn(guest);", "use:checkIn"),
        ("await verifyCalled(spy).times(2);", "use:verifyCalled"),
        ("return ensureClosed(door);", "use:ensureClosed"),
        ("checks?.closed?.(door);", "use:checks"),
        ("(await checkRow(a))!;", "use:checkRow"),
        ("foo.checkRow(a);", "use:foo"),
    ];
    for (statements, expected) in cases {
        assert_eq!(helpers(&in_test(statements)), [expected], "{statements}");
    }
}

#[test]
fn a_test_that_asserts_or_ends_otherwise_uses_none() {
    let statements = [
        "expect(a).toBe(1); checkRow(a);",
        "assert.equal(a, 1); checkRow(a);",
        "const result = checkRow(a);",
        "this.assertAll();",
        "(await helper).checkRow(a);",
    ];
    for each in statements {
        assert!(helpers(&in_test(each)).is_empty(), "{each}");
    }
}

#[test]
fn only_the_callbacks_of_tests_are_read() {
    for head in [
        "test.each(rows)",
        "it.only",
        "test.skipIf(flag)",
        "test.each`\n  a | b\n`",
        "it.concurrent.each(rows)",
    ] {
        let text = format!("{head}('a', function () {{\n  checkRow(1);\n}});\n");
        assert_eq!(helpers(&text), ["use:checkRow"], "{head}");
    }
    for head in ["beforeAll", "describe", "test.beforeEach", "test.step", "it['only']"] {
        assert!(
            helpers(&format!("{head}('a', () => checkRow(1));\n")).is_empty(),
            "{head}"
        );
    }
}

#[test]
fn a_function_that_asserts_or_throws_defines_a_helper() {
    let cases: [(&str, &[&str]); 6] = [
        ("function ok(r) { expect(r.ok).toBe(true); }", &["def:ok"]),
        ("export const ok = (r) => assert(r.ok);", &["def:ok"]),
        (
            "const ok = function (r) { if (!r.ok) throw new Error('no'); };",
            &["def:ok"],
        ),
        ("function id(guest) { return guest.id; }", &[]),
        ("function ok(r): void;", &[]),
        ("const { ok } = helpers;", &[]),
    ];
    for (text, expected) in cases {
        assert_eq!(helpers(text), expected, "{text}");
    }
}

#[test]
fn the_reads_of_a_table_are_numbered_with_their_guards() {
    let read = "export const rows = await prisma.user.findMany({ where: { deletedAt: null } });\n";
    let reads = |text: &str| found(Measure::TableReads, "a.ts", text);
    assert_eq!(
        reads(&format!("{read}{read}prisma.user.findMany();\n").replacen("rows", "first", 1)),
        [
            "read:user#1",
            "guard:user:col:deletedAt#1",
            "read:user#2",
            "guard:user:col:deletedAt#2"
        ]
    );
    assert!(reads("const rows = await prisma.user.findMany( ;\n").is_empty());
    let many: String = (0..41)
        .map(|index| read.replace("rows", &format!("rows{index}")))
        .collect();
    let counted = reads(&many).into_iter().filter(|entry| entry.starts_with("read:"));
    assert_eq!(counted.count(), 40);
}

#[test]
fn a_file_votes_for_the_spacing_of_its_boundaries() {
    let guard = "if (a) {\n  run(a);\n}\n";
    let votes = |file: &str, text: &str| found(Measure::BlankLines, file, text);
    let padded = format!("const a = read();\n\n{guard}\n{guard}\n{guard}");
    let compact = format!("const a = read();\n{guard}{guard}{guard}");
    for (open, close) in [
        ("", ""),
        ("function f() {\n", "}\n"),
        ("class A {\n  static {\n", "}\n}\n"),
        ("switch (x) {\n  case 1:\n", "}\n"),
    ] {
        assert_eq!(votes("a.ts", &format!("{open}{padded}{close}")), ["padded"]);
        assert_eq!(votes("a.ts", &format!("{open}{compact}{close}")), ["compact"]);
    }
    assert!(votes("a.d.ts", &padded).is_empty());
    assert!(votes("a.ts", "const = ;").is_empty());
    assert!(votes("a.ts", "const a = read();\nrun(a);\n").is_empty());
}

#[test]
fn jsx_measures_give_the_option_most_places_follow() {
    let quotes = [
        ("<a href=\"x\" rel=\"y\" id='z' />;", vec!["double"]),
        ("<a href='x' />;", vec!["single"]),
        ("<a href=\"x\" id='y' />;", vec![]),
        ("<a title='say \"hi\"' label={\"x\"} on />;", vec![]),
    ];
    for (text, expected) in quotes {
        assert_eq!(found(Measure::JsxQuotes, "a.tsx", text), expected, "{text}");
    }
    let brackets = [
        ("<A\n  b=\"1\"\n>\n  x\n</A>;", vec!["newLine"]),
        ("<A\n  b=\"1\">\n  x\n</A>;", vec!["sameLine"]),
        ("<A\n  b=\"1\"\n/>;", vec![]),
        ("<A b=\"1\">\n  x\n</A>;", vec![]),
    ];
    for (text, expected) in brackets {
        assert_eq!(found(Measure::JsxBrackets, "a.jsx", text), expected, "{text}");
    }
}

#[test]
fn route_auth_reads_routes_handlers_and_global_guards() {
    let express = "import express from 'express';\nconst app = express();\napp.get('/a', requireAuth, requireAuth, list);\napp.get('/health', list);\n";
    assert_eq!(
        found(Measure::RouteAuth, "a.ts", express),
        [
            "h:route#1",
            "a:route#1",
            "s:route:requireAuth#1",
            "h:route#2",
            "p:route#2"
        ]
    );
    let nest = "import { Controller, Get } from '@nestjs/common';\n@Controller() class A { @Get() @Roles() list() {} }\napp.useGlobalGuards(guard);\n";
    assert_eq!(
        found(Measure::RouteAuth, "a.ts", nest),
        ["h:nest#1", "a:nest#1", "s:nest:Roles#1", "g:nest"]
    );
}
