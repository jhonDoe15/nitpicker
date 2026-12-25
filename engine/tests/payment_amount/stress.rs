use super::messages;
use std::time::{Duration, Instant};

const LIMIT: Duration = Duration::from_secs(60);

fn finishes(group: &str, before: &str, body: &str, amount: &str) -> Vec<String> {
    let text = format!(
        "import {{ stripe }} from './stripe';
{before}
export async function pay(req, res) {{
{body}
  await stripe.paymentIntents.create({{ amount: {amount}, metadata: {{ productId: req.body.productId }} }});
}}
"
    );
    let start = Instant::now();
    let found = messages(group, &text);
    assert!(start.elapsed() < LIMIT, "{group} took {:?}", start.elapsed());
    found
}

fn lines(count: usize, line: impl Fn(usize) -> String) -> String {
    (0..count).map(line).collect()
}

pub fn values_that_hold_themselves_end() {
    let dag = format!(
        "let o = {{ a: req.body.price, b: 1 }};\n{}",
        lines(40, |_| "if (req.q) { o = { a: o, b: o }; }\n".into())
    );
    finishes("dag-merge", "", &dag, "o.a");
    finishes("dag-hand", "const f = (o) => o.a;", &dag, "f(o)");
    let wide = format!(
        "const o0 = req.body.price;\n{}store(o7);",
        lines(7, |at| {
            let fields: String = (0..20).map(|key| format!("k{key}: o{at}, ")).collect();
            format!("const o{} = {{ {fields} }};\n", at + 1)
        })
    );
    finishes("wide", "", &wide, "o7");
}

pub fn classes_and_schemas_that_repeat_end() {
    let class = "class S { price = new S().price; }";
    finishes("class-of-itself", class, "", "new S().price");
    let schemas = format!(
        "import {{ z }} from 'zod';\nconst s0 = z.object({{ price: z.literal(1) }});\n{}",
        lines(24, |at| format!(
            "const s{} = z.object({{ a: s{at}, b: s{at} }});\n",
            at + 1
        ))
    );
    finishes("deep-schema", &schemas, "const x = s24.parse(req.body).price;", "x");
}

pub fn long_handlers_end() {
    let sums = format!(
        "let x = req.body.price;\n{}",
        lines(3000, |at| format!("x = x + req.body.p{at};\n"))
    );
    finishes("long-sums", "", &sums, "x");
    let branches = format!(
        "{}",
        lines(3000, |at| format!(
            "const v{at} = req.body.a{at};\nif (v{at}) log(v{at});\n"
        ))
    );
    finishes("long-branches", "", &branches, "req.body.price");
    let levels = lines(10, |level| {
        let calls: String = (0..60).map(|_| format!("f{}(p); ", level + 1)).collect();
        format!("function f{level}(p) {{ {calls}return p; }}\n")
    });
    let found = finishes(
        "many-calls",
        &format!("{levels}function f10(p) {{ return p; }}"),
        "",
        "f0(req.body.price)",
    );
    assert!(
        found.is_empty(),
        "a handler that reaches a limit is left alone: {found:?}"
    );
}
