//! `writes/Unsafe.java`: the writes that a second attempt repeats: a payment without an idempotency key, a plain
//! SQL insert, a message without a deduplication id.
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ARETURN, GETFIELD, GETSTATIC};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Const;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::{Identity, Origins};
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::summaries;
use crate::java::effects::kinds::summaries::{Sum, Summaries};
use crate::java::effects::kinds::table::{DATABASE, MESSAGE as MESSAGE_KIND};
use crate::java::effects::kinds::targets::Call;
use regex::Regex;
use std::rc::Rc;
use std::sync::LazyLock;

pub const PAYMENT: &str = "payment";
pub const INSERT: &str = "insert";
pub const MESSAGE: &str = "message";
const IDEMPOTENCY_KEYS: &[&str] = &["setIdempotencyKey"];
const DEDUPLICATION_IDS: &[&str] = &[
    "messageDeduplicationId",
    "withMessageDeduplicationId",
    "setMessageDeduplicationId",
];
const CARRIERS: &[&str] = &[
    "com/stripe/net/RequestOptions",
    "software/amazon/awssdk/services/sqs/model/SendMessageRequest",
    "software/amazon/awssdk/services/sqs/model/SendMessageBatchRequest",
    "software/amazon/awssdk/services/sns/model/PublishRequest",
    "com/amazonaws/services/sqs/model/SendMessageRequest",
    "com/amazonaws/services/sqs/model/SendMessageBatchRequest",
    "com/amazonaws/services/sns/model/PublishRequest",
];
const SQL_OWNERS: &[&str] = &["java/sql/Connection", "org/springframework/jdbc/core/simple/JdbcClient"];
/// `UPSERT_TEXT`, on text with ASCII letters in lower case.
static UPSERT: LazyLock<Regex> = LazyLock::new(|| {
    let space = r"(?-u:\s)+";
    let pattern = format!(
        "on{space}conflict|on{space}duplicate{space}key|insert{space}ignore|insert{space}or{space}(ignore|replace)"
    );
    Regex::new(&pattern).expect("pattern")
});

/// Java's `\s`.
pub fn space(unit: char) -> bool {
    matches!(unit, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

/// `INSERT_TEXT`: SQL that starts with `insert`.
fn insert_text(text: &str) -> bool {
    let lower = text.trim_start_matches(space).to_ascii_lowercase();
    lower
        .strip_prefix("insert")
        .and_then(|rest| rest.chars().next())
        .is_some_and(space)
}

fn one(kind: &str, label: String) -> Sum {
    Sum(vec![(kind.to_string(), Rc::new(vec![label]))])
}

/// `Unsafe.direct`, the classifier.
pub fn direct(program: &Program, _summaries: &Summaries, call: &Call) -> Option<Sum> {
    let target = &call.target;
    let label = || summaries::label(&target.owner, &target.name, &target.desc);
    let kind = program.kinds.direct(&target.owner, &target.name, &target.desc);
    let payment = &*target.name == "create"
        && (target.owner.starts_with("com/stripe/model/") || target.owner.starts_with("com/stripe/service/"));
    if payment {
        return Some(if passes(program, call, IDEMPOTENCY_KEYS) {
            Sum::default()
        } else {
            one(PAYMENT, label())
        });
    }
    if kind == Some(MESSAGE_KIND) {
        return Some(if passes(program, call, DEDUPLICATION_IDS) {
            Sum::default()
        } else {
            one(MESSAGE, label())
        });
    }
    let sql = kind == Some(DATABASE) || program.index.is_subtype_of_any(&target.owner, SQL_OWNERS);
    if sql && plain_insert(call) {
        return Some(one(INSERT, label()));
    }
    kind.map(|_| Sum::default())
}

fn passes(program: &Program, call: &Call, markers: &[&str]) -> bool {
    let flow = &call.flow;
    if flow.call(call.index).is_none() || !flow.analyzed() {
        return false;
    }
    let origins = Origins::new(flow);
    let operands = flow.operands(call.index);
    if operands
        .iter()
        .any(|operand| origins.depends_on(Some(operand), |index| flow.calls_one_of(index, markers)))
    {
        return true;
    }
    for (position, argument) in descriptor::arguments(&call.target.desc).iter().enumerate() {
        let carrier = descriptor::object_name(argument);
        if carrier.is_some_and(|kind| CARRIERS.contains(&kind)) {
            let identity = origins.identity(flow.argument(call.index, position));
            if carried(program, &identity, flow, markers) {
                return true;
            }
        }
    }
    false
}

fn carried(program: &Program, identity: &Identity, flow: &MethodFlow, markers: &[&str]) -> bool {
    if !identity.parameters.is_empty() {
        return true;
    }
    identity.terminals.items().iter().any(|terminal| {
        let at = *terminal as usize;
        let field = flow.is(at, GETFIELD) || flow.is(at, GETSTATIC);
        field
            || flow
                .call(at)
                .is_some_and(|helper| returns_marked(program, &helper.owner, &helper.name, &helper.desc, markers))
    })
}

fn returns_marked(program: &Program, owner: &str, name: &str, desc: &str, markers: &[&str]) -> bool {
    let Some((declaring, method)) = program.declaration(owner, name, desc) else {
        return false;
    };
    let Some(body) = program.body(&declaring, method) else {
        return false;
    };
    if !body.analyzed() {
        return false;
    }
    let origins = Origins::new(&body);
    (0..body.len()).any(|index| {
        let operand = body
            .operands(index)
            .first()
            .copied()
            .filter(|_| body.is(index, ARETURN));
        operand.is_some_and(|operand| origins.depends_on(Some(operand), |at| body.calls_one_of(at, markers)))
    })
}

fn plain_insert(call: &Call) -> bool {
    let flow = &call.flow;
    if flow.call(call.index).is_none() || !flow.analyzed() {
        return false;
    }
    let origins = Origins::new(flow);
    for (position, argument) in descriptor::arguments(&call.target.desc).iter().enumerate() {
        if *argument != "Ljava/lang/String;" {
            continue;
        }
        let sources = origins.identity(flow.argument(call.index, position)).terminals;
        let insert = |source: &u32| match flow.insn(*source as usize).map(|insn| &insn.operand) {
            Some(Operand::Ldc(Const::Text(text))) => insert_text(text) && !UPSERT.is_match(&text.to_ascii_lowercase()),
            _ => false,
        };
        if sources.items().iter().any(insert) {
            return true;
        }
    }
    false
}
