use super::hooks::{PORTED, is_ported};
use super::table::table;
use super::text::js::{coerce, join};
use super::workspace_scripts;
use crate::typescript::support::numbers::js_number;
use serde_json::{Value, json};
use std::path::Path;

fn specifiers(answer: &Value, field: &str) -> Vec<String> {
    let list = answer[field].as_array().expect(field);
    list.iter()
        .map(|input| format!("{}:{}", input["type"].as_str().unwrap_or("?"), input["specifier"]))
        .collect()
}

fn scripts(scripts: &Value, production: bool) -> Value {
    workspace_scripts(
        Path::new("/work/app"),
        &json!({ "name": "app", "scripts": scripts }),
        production,
    )
}

#[test]
fn reads_binaries_configs_and_expanded_scripts() {
    let answer = scripts(
        &json!({
            "build": "tsc -p tsconfig.build.json && vite build",
            "test": "NODE_OPTIONS='-r dotenv/config' vitest run --coverage",
            "e2e": "pnpm build --watch",
            "start": "node dist/server.js",
            "_word": "counted-binary",
            "-dash": "ignored-binary"
        }),
        false,
    );
    assert_eq!(answer["pending"], json!([]));
    assert_eq!(
        specifiers(&answer, "inputs"),
        [
            "binary:\"tsc\"",
            "binary:\"vite\"",
            "binary:\"vitest\"",
            "dependency:\"@vitest/coverage-v8\"",
            "deferResolve:\"dotenv/config\"",
            "binary:\"tsc\"",
            "binary:\"vite\"",
            "binary:\"counted-binary\"",
            "binary:\"node\"",
            "deferResolveEntry:\"dist/server.js\"",
        ]
    );
    assert_eq!(
        specifiers(&answer, "configs"),
        ["config:\"tsconfig.build.json\"", "config:\"tsconfig.build.json\""]
    );
}

#[test]
fn production_keeps_start_inputs_and_inputs_marked_production() {
    let answer = scripts(
        &json!({ "start": "node server.js", "dev": "node server.js && tailwindcss -i in.css" }),
        true,
    );
    assert_eq!(
        specifiers(&answer, "inputs"),
        [
            "binary:\"node\"",
            "deferResolveEntry:\"server.js\"",
            "entry:\"in.css\"",
            "binary:\"node\"",
            "deferResolveEntry:\"server.js\""
        ]
    );
}

#[test]
fn leaves_scripts_outside_the_supported_syntax_to_knip() {
    let answer = scripts(
        &json!({
            "a": "echo ${HOME:-$(x)}",
            "b": "vite |& tsc",
            "c": "select x in a; do y; done",
            "d": "((x) ) && y",
            "e": "a\\\nb",
            "f": 5,
            "g": "yarn --top-level build",
            "h": "eslint . > report.txt",
            "i": "\"unclosed"
        }),
        false,
    );
    assert_eq!(answer["pending"], json!(["a", "b", "c", "d", "e", "f", "g", "i"]));
    assert_eq!(specifiers(&answer, "inputs"), ["binary:\"eslint\""]);
}

#[test]
fn numbers_read_like_javascript() {
    assert_eq!(coerce("0x1f"), Some(super::text::js::Js::Number(31.0)));
    assert_eq!(coerce("1e3").map(|n| n.string()), Some(Some("1000".to_string())));
    assert_eq!(js_number(1e21), "1e+21");
    assert_eq!(js_number(0.000001), "0.000001");
    assert_eq!(js_number(1.5e-7), "1.5e-7");
    assert_eq!(coerce("1.").map(|n| n.string()), Some(Some("1".to_string())));
    assert_eq!(coerce("1E3"), Some(super::text::js::Js::Text("1E3".to_string())));
    assert_eq!(join("a/b", "../c/"), "a/c/");
    assert_eq!(join("/", ".."), "/");
}

#[test]
fn every_function_in_the_table_is_ported() {
    for (binary, args) in &table().binaries {
        for (kind, value) in [("args", &args.args), ("resolveInputs", &args.resolve_inputs)] {
            if let Some(digest) = value {
                assert!(is_ported(kind, &args.plugin, digest), "{binary} {kind} {digest}");
            }
        }
        if let Value::String(digest) = &args.from_args {
            assert!(
                is_ported("fromArgs", &args.plugin, digest),
                "{binary} fromArgs {digest}"
            );
        }
        if let Value::Array(items) = &args.config {
            for digest in items.iter().filter_map(|item| item.as_array()?.get(1)?.as_str()) {
                assert!(is_ported("config", &args.plugin, digest), "{binary} config {digest}");
            }
        }
    }
    assert_eq!(PORTED.len(), 24);
}

/// The knip files this port and the config reads follow, as reviewed. A knip upgrade that changes one fails here:
/// compare the change with the port, then update the digest.
const REVIEWED: [(&str, &str); 39] = [
    ("binaries/bash-parser.js", "1166fdede1c0c774"),
    ("binaries/fallback.js", "e6a17ebddc0a87e9"),
    ("binaries/index.js", "ccc3c391bf6dc30d"),
    ("binaries/plugins.js", "fce95476641da171"),
    ("binaries/resolvers/bun.js", "45250ba4b8a48a4d"),
    ("binaries/resolvers/bunx.js", "477e37a16dd01a59"),
    ("binaries/resolvers/find.js", "7cb2dc756e9492b3"),
    ("binaries/resolvers/index.js", "f551e12f5f8902f7"),
    ("binaries/resolvers/npm.js", "af18a8edb2186f80"),
    ("binaries/resolvers/npx.js", "1ee202e3a713072f"),
    ("binaries/resolvers/nub.js", "dc8ca57fa3c90906"),
    ("binaries/resolvers/pnpm.js", "41517f0070a5a9c7"),
    ("binaries/resolvers/pnpx.js", "7e8a3d7a0b2c431d"),
    ("binaries/resolvers/yarn.js", "b46284f6f6efa0f8"),
    ("binaries/util.js", "64e3ff046d90dceb"),
    ("manifest/helpers.js", "dd4d34b2e17d9495"),
    ("plugins/biome/index.js", "faf1c865737a4ab5"),
    ("plugins/borp/index.js", "27be5fdfa3a10321"),
    ("plugins/changesets/index.js", "dc5811a5ea1d81fd"),
    ("plugins/eslint/helpers.js", "78e5a09d26fc8002"),
    ("plugins/lint-staged/index.js", "38f3df7548e99479"),
    ("plugins/mocha/index.js", "8c603bee943cfb80"),
    ("plugins/nest/index.js", "7e0dae60b4c594ce"),
    ("plugins/next/index.js", "b9381671b0b3a957"),
    ("plugins/prettier/index.js", "3e0599ff752f93e8"),
    ("plugins/prisma/index.js", "1ac487beb0b66f4c"),
    ("plugins/react-email/index.js", "bca18664b9bb5d98"),
    ("plugins/tsdown/index.js", "3490048291381a9b"),
    ("plugins/typescript/index.js", "c16bd3abb0f85198"),
    ("plugins/vitest/helpers.js", "9e0abf8ef8966b3c"),
    ("util/array.js", "16e8544afc0391ff"),
    ("util/fs.js", "a0004f04c8fc86a7"),
    ("util/input.js", "2a60a560503e8850"),
    ("util/loader.js", "11fa01ca82e6b44a"),
    ("util/modules.js", "efc497f75a75069a"),
    ("util/object.js", "e7d17f3a0d0786e7"),
    ("util/parse-args.js", "9435a363b648090c"),
    ("util/plugin.js", "9ddfe1285b5714a2"),
    ("util/scripts.js", "d0fc0d3824cd39bb"),
];

#[test]
fn knip_sources_are_the_ones_this_port_follows() {
    let written: Value = serde_json::from_str(include_str!("table/args.json")).expect("args.json");
    let listed = written["sources"].as_object().expect("sources").iter();
    let mut sources: Vec<(&str, &str)> = listed
        .map(|(file, digest)| (file.as_str(), digest.as_str().expect("digest")))
        .collect();
    sources.sort_unstable();
    let mut reviewed = REVIEWED.to_vec();
    reviewed.sort_unstable();
    assert_eq!(sources, reviewed);
}

#[test]
fn review_edge_cases_are_left_to_knip_or_read_like_knip() {
    let answer = scripts(
        &json!({
            "a": "node --_=abc",
            "b": "foo ----=x -- tsc",
            "c": "'$(npm bin)/tsc' -p x",
            "d": "npx 'a\u{2028}@1'",
            "__proto__": "eslint ."
        }),
        false,
    );
    assert_eq!(answer["pending"], json!(["a", "b", "d", "__proto__"]));
    let npm_bin = scripts(&json!({ "c": "'$(npm bin)/tsc' -p x" }), false);
    assert_eq!(specifiers(&npm_bin, "inputs"), ["binary:\"tsc\""]);
    assert_eq!(specifiers(&npm_bin, "configs"), ["config:\"x/tsconfig.json\""]);
    let entries = scripts(&json!({ "build": "tsdown --entry.2=a --entry.1=b --entry.x=c" }), false);
    let entries = specifiers(&entries, "inputs");
    assert_eq!(
        entries,
        ["binary:\"tsdown\"", "entry:\"b\"", "entry:\"a\"", "entry:\"c\""]
    );
}

#[test]
fn reads_line_breaks_comments_expansions_and_command_substitutions_like_knip() {
    let lines = scripts(
        &json!({ "a": "tsc -p a.json \\\n  && vite build # done\n\n# next\neslint $DIR ${{ inputs.x }}" }),
        false,
    );
    assert_eq!(lines["pending"], json!([]));
    assert_eq!(
        specifiers(&lines, "inputs"),
        ["binary:\"tsc\"", "binary:\"vite\"", "binary:\"eslint\""]
    );
    assert_eq!(specifiers(&lines, "configs"), ["config:\"a.json\""]);
    let substituted = scripts(
        &json!({ "a": "V=$(tsx gen.ts) node \"$(pwd)/x.js\" $(echo \"a b\")" }),
        false,
    );
    assert_eq!(
        specifiers(&substituted, "inputs"),
        [
            "binary:\"node\"",
            "entry:\"$(pwd)/x.js\"",
            "binary:\"tsx\"",
            "deferResolveEntry:\"gen.ts\"",
            "binary:\"pwd\"",
            "binary:\"echo\""
        ]
    );
    for refused in [
        "a\n;b",
        "echo \"$(a \"${X}\")\"",
        "echo $(a $((b)))",
        "echo ${X:-$(a)}",
        "echo $((\"1\"))",
        "x\\\ny",
        "eslint $( #)$(tsx a)",
        "node ${{ a ' }} b",
    ] {
        assert_eq!(
            scripts(&json!({ "a": refused }), false)["pending"],
            json!(["a"]),
            "{refused}"
        );
    }
    let nested = |depth: usize| format!("{}b{}", "if a; then ".repeat(depth), "; fi".repeat(depth));
    assert_eq!(scripts(&json!({ "a": nested(64) }), false)["pending"], json!([]));
    assert_eq!(scripts(&json!({ "a": nested(65) }), false)["pending"], json!(["a"]));
}

#[test]
fn reads_if_for_while_and_until_blocks_in_the_order_knip_walks_them() {
    let script = concat!(
        "if [ -f a ] && ! tsc -p a.json; then\n  vite build\n",
        "elif [[ -n \"$CI\" && ! -d dist ]]; then eslint $(tsx gen.ts)\nelse jest; fi > log\n",
        "for f in $(rimraf x) *.js; do node \"$f\" b.js; done\n",
        "cat list | while read -r f; do prettier \"$f\"; done\nuntil ! mocha; do sleep 1; done",
    );
    let answer = scripts(&json!({ "a": script }), false);
    assert_eq!(answer["pending"], json!([]));
    assert_eq!(
        specifiers(&answer, "inputs"),
        [
            "binary:\"tsc\"",
            "binary:\"vite\"",
            "binary:\"eslint\"",
            "binary:\"jest\"",
            "binary:\"node\"",
            "entry:\"$f\"",
            "binary:\"cat\"",
            "binary:\"read\"",
            "binary:\"prettier\"",
            "binary:\"mocha\"",
            "binary:\"sleep\"",
            "binary:\"tsx\"",
            "deferResolveEntry:\"gen.ts\"",
        ]
    );
    for refused in [
        "if a; then b; fi c",
        "if a; then fi",
        "if a then b; fi",
        "for 1 in a; do b; done",
        "while a; do b; done fi",
        "a | ! b",
        "[[ a b ]] && c",
        "[[ $x =~ <(v) ]] && c",
        "[[ -f ]]",
        "[[ ! ]]",
        "[[ a ]]x",
    ] {
        assert_eq!(
            scripts(&json!({ "a": refused }), false)["pending"],
            json!(["a"]),
            "{refused}"
        );
    }
    let nested = |depth: usize| format!("{}b{}", "if a; then ".repeat(depth), "; fi".repeat(depth));
    assert_eq!(scripts(&json!({ "a": nested(64) }), false)["pending"], json!([]));
    assert_eq!(scripts(&json!({ "a": nested(65) }), false)["pending"], json!(["a"]));
}

#[test]
fn reads_groups_escapes_and_parameter_operators_like_knip() {
    let script = concat!(
        "(cd x && vite build) || { echo \"fail \\\"x\\\"\"; tsc -p a\\ b.json; } > log\n",
        "node ${SCRIPT:-scripts/a.js} \"${{ inputs.x || 'b' }}\" $(node -p \"require('./v.js')\")\n",
        "find dist -exec sha256sum {} + ; eslint {a,b}.js",
    );
    let answer = scripts(&json!({ "a": script }), false);
    assert_eq!(answer["pending"], json!([]));
    assert_eq!(
        specifiers(&answer, "inputs"),
        [
            "binary:\"cd\"",
            "binary:\"vite\"",
            "binary:\"echo\"",
            "binary:\"tsc\"",
            "binary:\"node\"",
            "entry:\"${SCRIPT:-scripts/a.js}\"",
            "binary:\"find\"",
            "binary:\"sha256sum\"",
            "binary:\"eslint\"",
            "binary:\"node\"",
        ]
    );
    assert_eq!(specifiers(&answer, "configs"), ["config:\"a b.json\""]);
    for refused in [
        "echo ${X:-$(a)}",
        "echo {a,(b)}",
        "{ a; }x",
        "{ a }",
        "( )",
        "(a) b",
        "i\\\nf a; then b; fi",
        "echo ${X:-`a`}",
        "echo $'a",
    ] {
        assert_eq!(
            scripts(&json!({ "a": refused }), false)["pending"],
            json!(["a"]),
            "{refused}"
        );
    }
}

#[test]
fn reads_redirections_here_documents_and_quoted_line_breaks_like_knip() {
    let script = concat!(
        "tsc -p a.json 2>&1 | tee log >&2 && vite build &>/dev/null\n",
        "eslint . >| report.txt 2>/dev/null; jest <<< \"$(rimraf x)\"\n",
        "node <<-'EOF' > out\n\tnode inside.js\n\tEOF\n",
        "cat <<EOF 3<in | prettier --check\n$(tsx gen.ts)\nEOF\n",
        "mocha 'a\n b.js' \"c\td.js\"",
    );
    let answer = scripts(&json!({ "a": script }), false);
    assert_eq!(answer["pending"], json!([]));
    assert_eq!(
        specifiers(&answer, "inputs"),
        [
            "binary:\"tsc\"",
            "binary:\"tee\"",
            "binary:\"vite\"",
            "binary:\"eslint\"",
            "binary:\"jest\"",
            "binary:\"node\"",
            "binary:\"cat\"",
            "binary:\"prettier\"",
            "binary:\"mocha\"",
            "entry:\"a\\n b.js\"",
            "entry:\"c\\td.js\"",
        ]
    );
    for refused in [
        "a <(b)",
        "a >(b)",
        "a {fd}>x",
        "a >",
        "a 2> #x",
        "a |& b",
        "cat <<",
        "cat << #x",
        "cat <<$X\nb\n$X",
        "cat <<`x`\nb",
        "cat <<\"E$F\"\nb",
        "cat <<'E\nb",
    ] {
        assert_eq!(
            scripts(&json!({ "a": refused }), false)["pending"],
            json!(["a"]),
            "{refused}"
        );
    }
}

#[test]
fn reads_backquotes_like_knip() {
    let script = "VERSION=`node -p 1` tsx \"`dirname a`/b.ts\" && echo \"v`eslint \\`c8 x\\` \\\"d.js\\\"`\"";
    let answer = scripts(&json!({ "a": script }), false);
    assert_eq!(answer["pending"], json!([]));
    let binaries = ["tsx", "echo", "node", "dirname", "eslint", "c8", "x"].map(|name| format!("binary:\"{name}\""));
    let mut expected = binaries.to_vec();
    expected.insert(1, "deferResolveEntry:\"`dirname a`/b.ts\"".to_string());
    assert_eq!(specifiers(&answer, "inputs"), expected);
    for refused in ["echo `a", "echo `a\\", "echo ${X:-`a`}", "echo $(a `b`)"] {
        assert_eq!(
            scripts(&json!({ "a": refused }), false)["pending"],
            json!(["a"]),
            "{refused}"
        );
    }
}

#[test]
fn reads_case_blocks_without_walking_them_like_knip() {
    let script = concat!(
        "tsc; case \"$1\" in\n  -h|--help) mocha a.js ;;\n  (*.js) vitest; jest ;&\n",
        "  *) prettier ;;&\nesac > out && rimraf dist",
    );
    let answer = scripts(&json!({ "a": script }), false);
    assert_eq!(answer["pending"], json!([]));
    assert_eq!(specifiers(&answer, "inputs"), ["binary:\"tsc\"", "binary:\"rimraf\""]);
    for refused in [
        "echo $(echo case)",
        "case x in a) b",
        "case x in a) b;; c) d",
        "a ;; b",
        "a ;& b",
        "case x a) b;; esac",
        "case x in a b) c;; esac",
        "case x in a) b) c;; esac",
        "case x in a) b esac",
        "case x in ) a;; esac",
        "case x in a) if b; then c;; fi;; esac",
    ] {
        assert_eq!(
            scripts(&json!({ "a": refused }), false)["pending"],
            json!(["a"]),
            "{refused}"
        );
    }
}

#[test]
fn reads_multi_line_and_nested_command_substitutions_like_knip() {
    let script = concat!(
        "X=$(dirname $(which node)) tsx a.ts; echo \"$(\n  # a comment )\n  eslint \"(x)\" && ",
        "(cd y && c8) )\" $(\nmocha\n)",
    );
    let answer = scripts(&json!({ "a": script }), false);
    assert_eq!(answer["pending"], json!([]));
    let names = ["tsx", "echo", "dirname", "which", "eslint", "cd", "c8", "mocha"];
    let mut expected: Vec<String> = names.iter().map(|name| format!("binary:\"{name}\"")).collect();
    expected.insert(1, "deferResolveEntry:\"a.ts\"".to_string());
    assert_eq!(specifiers(&answer, "inputs"), expected);
    for refused in [
        "echo $(a <<E\nE\n)",
        "echo $(echo $((1)))",
        "echo $(a <(b))",
        "echo $(a # b)",
        "echo $(a ((b)))",
    ] {
        assert_eq!(
            scripts(&json!({ "a": refused }), false)["pending"],
            json!(["a"]),
            "{refused}"
        );
    }
}

#[test]
fn reads_background_jobs_like_knip() {
    let answer = scripts(
        &json!({ "a": "vite & tsc && (mocha &); eslint . &\nc8 & (rimraf dist)" }),
        false,
    );
    assert_eq!(answer["pending"], json!([]));
    let names = ["vite", "tsc", "mocha", "eslint", "c8", "rimraf"];
    let expected: Vec<String> = names.iter().map(|name| format!("binary:\"{name}\"")).collect();
    assert_eq!(specifiers(&answer, "inputs"), expected);
    for refused in ["a |& b", "a & && b", "a &; b", "& a"] {
        assert_eq!(
            scripts(&json!({ "a": refused }), false)["pending"],
            json!(["a"]),
            "{refused}"
        );
    }
}

#[test]
fn reads_ansi_c_and_locale_quotes_like_knip() {
    let answer = scripts(
        &json!({ "a": "node $'b\\x2ejs' && tsx $\"c.ts\" $\"$(eslint)\"" }),
        false,
    );
    assert_eq!(answer["pending"], json!([]));
    let expected = [
        "binary:\"node\"",
        "deferResolveEntry:\"b.js\"",
        "binary:\"tsx\"",
        "deferResolveEntry:\"c.ts\"",
        "binary:\"eslint\"",
    ];
    assert_eq!(specifiers(&answer, "inputs"), expected);
    for refused in ["echo $'\\uD800'", "echo $'a", "echo $'\\c\u{1F600}'"] {
        assert_eq!(
            scripts(&json!({ "a": refused }), false)["pending"],
            json!(["a"]),
            "{refused}"
        );
    }
}

#[test]
fn skips_calls_to_functions_defined_by_a_whole_statement_like_knip() {
    let script =
        "f() { tsc; }; f && function g { eslint; }; g; f; h() ( mocha ) > o\nh && echo $(function k { c8; }; k) && k";
    let answer = scripts(&json!({ "a": script }), false);
    assert_eq!(answer["pending"], json!([]));
    let names = ["tsc", "eslint", "g", "mocha", "echo", "k", "c8"];
    let expected: Vec<String> = names.iter().map(|name| format!("binary:\"{name}\"")).collect();
    assert_eq!(specifiers(&answer, "inputs"), expected);
    for refused in ["f!() { a; }", "A=1 f() { a; }", "f() ;", "f (x) { a; }", "echo a(b)"] {
        assert_eq!(
            scripts(&json!({ "a": refused }), false)["pending"],
            json!(["a"]),
            "{refused}"
        );
    }
}
