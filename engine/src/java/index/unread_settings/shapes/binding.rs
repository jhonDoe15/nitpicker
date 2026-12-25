use crate::java::bytecode::annotations::Annotation;
use crate::java::bytecode::class::{ACC_RECORD, ACC_STATIC, ACC_SYNTHETIC, ClassFile, Method};
use crate::java::bytecode::code::{Code, Insn, Operand, opcodes};
use crate::java::bytecode::descriptor;

const RENAMES: &str = "Lorg/springframework/boot/context/properties/bind/Name;";
const PRIVATE: u32 = 0x0002;
const UNDERSTOOD: [&str; 13] = [
    "Llombok/",
    "Ljakarta/validation/",
    "Ljavax/validation/",
    "Lorg/hibernate/validator/constraints/",
    "Lorg/springframework/boot/context/properties/",
    "Lorg/springframework/boot/convert/",
    "Lorg/springframework/lang/",
    "Lorg/jspecify/annotations/",
    "Lorg/jetbrains/annotations/",
    "Ljakarta/annotation/Non",
    "Ljakarta/annotation/Nullable;",
    "Ljavax/annotation/Non",
    "Ljavax/annotation/Nullable;",
];

pub fn understood(annotation: &Annotation) -> bool {
    understood_name(&annotation.desc)
}

pub fn understood_name(desc: &str) -> bool {
    desc != RENAMES && UNDERSTOOD.iter().any(|known| desc.starts_with(known))
}

fn capitalized(field: &str) -> String {
    let mut letters = field.chars();
    letters
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

pub fn setter(field: &str) -> String {
    format!("set{}", capitalized(field))
}

pub fn getters(field: &str) -> [String; 3] {
    let name = capitalized(field);
    [format!("get{name}"), format!("is{name}"), field.to_string()]
}

pub fn dashed(field: &str) -> String {
    let mut found = String::new();
    for letter in field.chars() {
        if letter.is_uppercase() && !found.is_empty() {
            found.push('-');
        }
        found.extend(letter.to_lowercase());
    }
    found
}

pub fn binds(class: &ClassFile, field: &str, desc: &str) -> bool {
    constructor(class).is_some_and(|found| through_constructor(class, found, field, desc))
        || through_setter(class, field, desc)
}

fn constructor(class: &ClassFile) -> Option<&Method> {
    let written = |method: &&Method| &*method.name == "<init>" && method.access & ACC_SYNTHETIC == 0;
    let mut found = class.methods.iter().filter(written);
    let only = found.next()?;
    (found.next().is_none() && &*only.desc != "()V").then_some(only)
}

fn through_setter(class: &ClassFile, field: &str, desc: &str) -> bool {
    let (name, parameters) = (setter(field), format!("({desc})"));
    let mut setters = class
        .methods
        .iter()
        .filter(|method| *method.name == *name && method.access & ACC_SYNTHETIC == 0);
    let Some(found) = setters.next() else { return false };
    setters.next().is_none()
        && found.access & (PRIVATE | ACC_STATIC) == 0
        && descriptor::parameters(&found.desc) == parameters
        && found.code.as_ref().is_some_and(|code| {
            instructions(code)
                .iter()
                .all(|insn| only_stores(insn, &class.name, field))
        })
}

fn instructions(code: &Code) -> Vec<&Insn> {
    code.nodes.iter().filter_map(|node| node.insn()).collect()
}

fn only_stores(insn: &Insn, owner: &str, field: &str) -> bool {
    match &insn.operand {
        Operand::Field(member) => insn.opcode == opcodes::PUTFIELD && *member.owner == *owner && *member.name == *field,
        Operand::Method(member) => checks_null(&member.owner, &member.name),
        Operand::Dynamic(_) | Operand::MultiNewArray { .. } | Operand::Switch(_) => false,
        _ => insn.opcode != opcodes::ATHROW,
    }
}

pub fn checks_null(owner: &str, name: &str) -> bool {
    matches!(
        (owner, name),
        (
            "java/util/Objects",
            "requireNonNull" | "nonNull" | "isNull" | "equals" | "requireNonNullElse"
        ) | ("org/springframework/util/Assert", "notNull")
            | ("com/google/common/base/Preconditions", "checkNotNull")
            | ("lombok/NonNull", _)
    )
}

fn components(class: &ClassFile) -> Vec<&str> {
    let fields = class
        .fields
        .iter()
        .filter(|field| class.access & ACC_RECORD != 0 && field.access & ACC_STATIC == 0);
    fields.map(|field| &*field.name).collect()
}

fn through_constructor(class: &ClassFile, method: &Method, field: &str, desc: &str) -> bool {
    let Some(code) = &method.code else { return false };
    let components = components(class);
    let mut slot = 1;
    for (at, argument) in descriptor::arguments(&method.desc).into_iter().enumerate() {
        let written = method.parameters.get(at).and_then(|(name, _)| name.as_deref());
        let local = code
            .locals
            .iter()
            .find(|local| usize::from(local.index) == slot)
            .map(|local| &*local.name);
        if components.get(at).copied().or(written).or(local) == Some(field) {
            let lists = [
                &method.visible_parameter_annotations,
                &method.invisible_parameter_annotations,
            ];
            let annotations = lists.into_iter().filter_map(|list| list.get(at)).flatten();
            return argument == desc && annotations.into_iter().all(understood) && only_kept(code, slot, field);
        }
        slot += usize::from(descriptor::size(argument));
    }
    false
}

fn only_kept(code: &Code, slot: usize, field: &str) -> bool {
    let list = instructions(code);
    let loads = list.iter().enumerate().filter(|(_, insn)| {
        matches!(insn.operand, Operand::Var(at) if usize::from(at) == slot)
            && (opcodes::ILOAD..=opcodes::ALOAD).contains(&insn.opcode)
    });
    let kept = |next: &Insn| match (&next.operand, next.opcode) {
        (Operand::Field(member), opcodes::PUTFIELD) => *member.name == *field,
        (Operand::Var(at), opcodes::ISTORE..=opcodes::ASTORE) => usize::from(*at) == slot,
        (_, opcodes::IFNULL | opcodes::IFNONNULL | opcodes::GOTO) => true,
        (Operand::Method(member), opcodes::INVOKESTATIC) => checks_null(&member.owner, &member.name),
        _ => false,
    };
    let mut found = loads.peekable();
    found.peek().is_some() && found.all(|(at, _)| list.get(at + 1).is_some_and(|next| kept(next)))
}
