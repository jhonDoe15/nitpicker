//! Class files no compiler writes: what the reader does with them, and that small ones stay cheap.
use super::class::{ClassFile, Options};
use super::code::{NOT_IN_LIST, Node, Operand};
use super::pool::{Const, Malformed};
use std::sync::Arc;

fn utf8(text: &str) -> Vec<u8> {
    [&[1, 0, text.len() as u8], text.as_bytes()].concat()
}

fn attribute(name: u8, declared: Option<u32>, body: &[u8]) -> Vec<u8> {
    let length = declared.unwrap_or(body.len() as u32);
    [&[0, name][..], &length.to_be_bytes(), body].concat()
}

/// A class `C` with one method `m()V`. Pool: 1 `C`, 2 class `C`, 3 `m`, 4 `()V`, 5 `Code`, 6 `BootstrapMethods`,
/// 7 `LocalVariableTable`, 8 `I`, 9 name-and-type `m:I`, 10 method `C.m:I`, 11 handle to it, then `extra`.
fn class(extra: &[Vec<u8>], method_attribute: &[u8], class_attributes: &[Vec<u8>]) -> Vec<u8> {
    let names = ["m", "()V", "Code", "BootstrapMethods", "LocalVariableTable", "I"]
        .map(utf8)
        .concat();
    let fixed = [
        utf8("C"),
        vec![7, 0, 1],
        names,
        vec![12, 0, 3, 0, 8, 10, 0, 2, 0, 9, 15, 6, 0, 10],
    ]
    .concat();
    let count = 12 + extra.len() as u16;
    let header = [
        &[0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 65][..],
        &count.to_be_bytes(),
        &fixed,
        &extra.concat(),
    ]
    .concat();
    let member = [
        &[0, 1, 0, 2, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 3, 0, 4, 0, 1][..],
        method_attribute,
    ]
    .concat();
    [
        header,
        member,
        vec![0, class_attributes.len() as u8],
        class_attributes.concat(),
    ]
    .concat()
}

fn code(max_stack: u8, instructions: &[u8], attributes: &[Vec<u8>]) -> Vec<u8> {
    let head = [0, max_stack, 0, 1, 0, 0, 0, instructions.len() as u8];
    [
        &head[..],
        instructions,
        &[0, 0, 0, attributes.len() as u8],
        &attributes.concat(),
    ]
    .concat()
}

#[test]
fn code_may_not_be_longer_than_its_attribute() {
    let body = code(0, &[0, 0, 0, 0xb1], &[]);
    let honest = class(&[], &attribute(5, None, &body), &[]);
    assert!(ClassFile::read(&honest, Options::default()).is_ok());
    let overlapping = [class(&[], &attribute(5, Some(0), &[]), &[]), body[2..].to_vec()].concat();
    let refused = ClassFile::read(&overlapping[..overlapping.len() - 2], Options::default()).err();
    assert_eq!(refused, Some(Malformed("code longer than its attribute")));
}

#[test]
fn a_dynamic_constant_is_built_once_however_often_it_is_used() {
    let levels = 14u8;
    let constants: Vec<Vec<u8>> = (0..levels).map(|level| vec![17, 0, level, 0, 9]).collect();
    let mut methods = vec![0, levels, 0, 11, 0, 0];
    for level in 1..levels {
        methods.extend([0, 11, 0, 4]);
        methods.extend([0, 11 + level].repeat(4));
    }
    let body = code(1, &[0x13, 0, 11 + levels, 0x57, 0xb1], &[]);
    let data = class(&constants, &attribute(5, None, &body), &[attribute(6, None, &methods)]);
    let class = ClassFile::read(&data, Options::default()).expect("readable");
    let nodes = &class.methods[0].code.as_ref().expect("code").nodes;
    let Some(Operand::Ldc(Const::Dynamic(top))) = nodes[0].insn().map(|insn| &insn.operand) else {
        panic!("no ldc")
    };
    let [Const::Dynamic(first), .., Const::Dynamic(last)] = &top.arguments[..] else {
        panic!("no arguments")
    };
    assert!(top.arguments.len() == 4 && Arc::ptr_eq(first, last));
    let without = ClassFile::read(&class_without_bootstrap(&constants, &body), Options::default()).err();
    assert_eq!(without, Some(Malformed("dynamic constant without bootstrap methods")));
}

fn class_without_bootstrap(constants: &[Vec<u8>], body: &[u8]) -> Vec<u8> {
    class(constants, &attribute(5, None, body), &[])
}

#[test]
fn a_variable_range_that_ends_inside_an_instruction_keeps_the_class_readable() {
    let table = attribute(7, None, &[0, 1, 0, 0, 0, 2, 0, 3, 0, 8, 0, 0]);
    let data = class(
        &[],
        &attribute(5, None, &code(1, &[0x11, 0, 0, 0x57, 0xb1], &[table])),
        &[],
    );
    let class = ClassFile::read(&data, Options::default()).expect("readable");
    let locals = &class.methods[0].code.as_ref().expect("code").locals;
    assert_eq!((locals[0].start, locals[0].end), (0, NOT_IN_LIST));
}

#[test]
fn versions_are_signed_as_in_asm() {
    let mut data = class(&[], &attribute(5, None, &code(0, &[0xb1], &[])), &[]);
    data[4] = 0x80;
    data[6] = 0x90;
    assert_eq!(
        ClassFile::read(&data, Options::default()).map(|class| class.version()),
        Ok(i32::MIN | 0x9041)
    );
    data[6] = 0;
    data[7] = 71;
    assert_eq!(
        ClassFile::read(&data, Options::default()).err(),
        Some(Malformed("unsupported class file version"))
    );
}

#[test]
fn line_number_zero_is_skipped_until_a_label_has_a_line_as_in_asm() {
    let lines = attribute(
        12,
        None,
        &[0, 5, 0, 0, 0, 0, 0, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0, 9, 0, 1, 0, 0],
    );
    let data = class(
        &[utf8("LineNumberTable")],
        &attribute(5, None, &code(0, &[0, 0xb1], &[lines])),
        &[],
    );
    let class = ClassFile::read(&data, Options::default()).expect("readable");
    let nodes = &class.methods[0].code.as_ref().expect("code").nodes;
    let lines: Vec<(u16, u32)> = nodes
        .iter()
        .filter_map(|node| {
            if let Node::Line { line, start } = node {
                Some((*line, *start))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(lines, [(7, 0), (0, 0), (9, 0)]);
    assert!(matches!(
        nodes[..],
        [Node::Label, _, _, _, Node::Insn(_), Node::Label, Node::Insn(_)]
    ));
}
