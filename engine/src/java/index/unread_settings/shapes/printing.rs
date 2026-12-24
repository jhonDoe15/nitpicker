use crate::java::bytecode::class::{ClassFile, Method};
use crate::java::bytecode::code::{Operand, opcodes};

const OWN_DESCRIPTIONS: [&str; 4] = ["equals", "hashCode", "toString", "canEqual"];
const TEXT: [&str; 9] = [
    "org/slf4j/",
    "org/apache/logging/log4j/",
    "org/apache/commons/logging/",
    "java/util/logging/",
    "java/io/PrintStream",
    "java/lang/String",
    "java/lang/StringBuilder",
    "java/lang/StringBuffer",
    "java/lang/System",
];

pub fn describes(class: &ClassFile, name: &str) -> bool {
    OWN_DESCRIPTIONS.contains(&name) || {
        let mut found = class.methods.iter().filter(|method| *method.name == *name).peekable();
        found.peek().is_some() && found.all(only_prints)
    }
}

fn only_prints(method: &Method) -> bool {
    let Some(code) = method.code.as_ref().filter(|_| method.desc.ends_with(")V") && !method.name.starts_with('<')) else {
        return false;
    };
    code.nodes.iter().filter_map(|node| node.insn()).all(|insn| match &insn.operand {
        Operand::Field(_) => !matches!(insn.opcode, opcodes::PUTFIELD | opcodes::PUTSTATIC),
        Operand::Method(member) => {
            let getter = member.desc.starts_with("()") && !member.desc.ends_with(")V");
            let named = member.name.starts_with("get") || member.name.starts_with("is") || &*member.name == "toString";
            TEXT.iter().any(|known| member.owner.starts_with(known)) || (getter && named) || &*member.name == "valueOf"
        }
        Operand::Dynamic(call) => &*call.bootstrap.member.owner == "java/lang/invoke/StringConcatFactory",
        _ => true,
    })
}
