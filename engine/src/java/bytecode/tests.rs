use super::analysis::source::SourceInterpreter;
use super::analysis::{self, Analysed, Interpreter, Value};
use super::class::{ClassFile, Options};
use super::code::opcodes::{BIPUSH, IADD, ICONST_0, ICONST_5, IINC, SIPUSH};
use super::code::{Insn, Node, Operand};
use std::path::Path;

fn fixture(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/bytecode/classes")
        .join(name);
    std::fs::read(path).expect("fixture class")
}

fn read(name: &str) -> ClassFile {
    ClassFile::read(&fixture(name), Options::default()).expect("readable")
}

/// A third interpreter, to show the trait carries one with its own values and state: int constants, folded
/// through `iinc` and `iadd`, and the constants a method returns.
#[derive(Default)]
struct Constants {
    returned: Vec<Option<i32>>,
}

#[derive(Clone, PartialEq, Debug)]
struct Known(Option<i32>, u8);

impl Value for Known {
    fn size(&self) -> u8 {
        self.1
    }
}

impl Interpreter for Constants {
    type Value = Known;

    fn new_value(&mut self, kind: Option<&str>) -> Known {
        Known(None, kind.map_or(1, super::descriptor::size))
    }
    fn new_operation(&mut self, _at: usize, insn: &Insn) -> Analysed<Known> {
        Ok(match (insn.opcode, &insn.operand) {
            (ICONST_0..=ICONST_5, _) => Known(Some(i32::from(insn.opcode - ICONST_0)), 1),
            (BIPUSH | SIPUSH, Operand::Int(value)) => Known(Some(*value), 1),
            (_, Operand::Ldc(constant)) => Known(None, constant.size()),
            _ => Known(None, 1),
        })
    }
    fn copy_operation(&mut self, _at: usize, _insn: &Insn, value: &Known) -> Analysed<Known> {
        Ok(value.clone())
    }
    fn unary_operation(&mut self, _at: usize, insn: &Insn, value: &Known) -> Analysed<Known> {
        Ok(match insn.operand {
            Operand::Iinc { by, .. } if insn.opcode == IINC => Known(value.0.map(|known| known + i32::from(by)), 1),
            _ => Known(None, 1),
        })
    }
    fn binary_operation(&mut self, _at: usize, insn: &Insn, first: &Known, second: &Known) -> Analysed<Known> {
        Ok(Known(
            first
                .0
                .zip(second.0)
                .filter(|_| insn.opcode == IADD)
                .map(|(a, b)| a + b),
            1,
        ))
    }
    fn ternary_operation(&mut self, _at: usize, _insn: &Insn, _values: [&Known; 3]) -> Analysed<Known> {
        Ok(Known(None, 1))
    }
    fn nary_operation(&mut self, _at: usize, _insn: &Insn, _values: &[Known]) -> Analysed<Known> {
        Ok(Known(None, 1))
    }
    fn return_operation(&mut self, _at: usize, _insn: &Insn, value: &Known, expected: Option<&Known>) -> Analysed<()> {
        assert!(expected.is_some());
        self.returned.push(value.0);
        Ok(())
    }
    fn merge(&mut self, first: &Known, second: &Known) -> Known {
        if first == second {
            first.clone()
        } else {
            Known(None, first.1.min(second.1))
        }
    }
}

#[test]
fn a_third_interpreter_runs_on_the_same_analyser() {
    let class = read("made/Odd.class");
    let wide = class
        .methods
        .iter()
        .find(|method| &*method.name == "wide")
        .expect("method");
    let mut constants = Constants::default();
    let frames = analysis::analyze(&class.name, wide, &mut constants).expect("analysable");
    assert_eq!(constants.returned, [Some(999)]);
    assert_eq!(frames.len(), wide.code.as_ref().expect("code").nodes.len());
}

#[test]
fn a_ret_returns_to_the_node_after_the_jsr_with_the_callers_values_in_unused_locals() {
    let class = read("made/Old.class");
    let method = class
        .methods
        .iter()
        .find(|method| &*method.name == "cleanup")
        .expect("method");
    let frames = analysis::analyze(&class.name, method, &mut SourceInterpreter).expect("analysable");
    let after_jsr = frames[3].as_ref().expect("reached");
    let producers: Vec<&[u32]> = after_jsr
        .locals()
        .iter()
        .map(super::analysis::source::SourceValue::producers)
        .collect();
    assert_eq!(producers, [&[][..], &[7], &[6]]);
    let ret = frames[8].as_ref().expect("reached");
    assert_eq!(ret.locals()[2].producers(), [6]);
}

#[test]
fn node_indices_serve_as_jump_targets_and_producers() {
    let class = read("shapes/Shapes.class");
    let table = class
        .methods
        .iter()
        .find(|method| &*method.name == "table")
        .expect("method");
    let code = table.code.as_ref().expect("code");
    let Some(Operand::Switch(switch)) = code.nodes.iter().find_map(|node| {
        node.insn()
            .map(|insn| &insn.operand)
            .filter(|operand| matches!(operand, Operand::Switch(_)))
    }) else {
        panic!("no switch");
    };
    assert_eq!((switch.min, switch.max, switch.targets.len()), (1, 4, 4));
    assert!(
        switch
            .targets
            .iter()
            .chain([&switch.default])
            .all(|target| code.nodes[*target as usize] == Node::Label)
    );
    let frames = analysis::analyze(&class.name, table, &mut SourceInterpreter).expect("analysable");
    let (index, _) = code
        .nodes
        .iter()
        .enumerate()
        .find(|(_, node)| {
            matches!(
                node.insn(),
                Some(Insn {
                    operand: Operand::Switch(_),
                    ..
                })
            )
        })
        .expect("switch");
    let key = frames[index].as_ref().expect("reached").stack()[0].producers();
    assert_eq!(
        code.nodes[key[0] as usize].insn().map(|insn| &insn.operand),
        Some(&Operand::Var(0))
    );
}

#[test]
fn skipped_parts_are_left_out_as_asm_leaves_them() {
    let data = fixture("shapes/Shapes.class");
    let headers = ClassFile::read(
        &data,
        Options {
            skip_code: true,
            ..Options::default()
        },
    )
    .expect("readable");
    assert!(headers.methods.iter().all(|method| method.code.is_none()));
    let bare = ClassFile::read(
        &data,
        Options {
            skip_debug: true,
            skip_frames: true,
            ..Options::default()
        },
    )
    .expect("readable");
    assert!(bare.source_file.is_none());
    for code in bare.methods.iter().filter_map(|method| method.code.as_ref()) {
        assert!(code.locals.is_empty());
        assert!(
            code.nodes
                .iter()
                .all(|node| matches!(node, Node::Label | Node::Insn(_)))
        );
    }
}

/// Any damaged class file is an error or a class, never a panic: every truncation and every single changed byte.
#[test]
fn damaged_class_files_do_not_panic() {
    for name in [
        "made/Odd.class",
        "made/Old.class",
        "shapes/Shapes$Pair.class",
        "shapes/Marks$Seen.class",
    ] {
        let data = fixture(name);
        let check = |data: &[u8]| {
            let Ok(class) = ClassFile::read(data, Options::default()) else {
                return;
            };
            for method in class
                .methods
                .iter()
                .filter(|method| method.code.as_ref().is_some_and(|code| code.max_locals < 512))
            {
                let _ = analysis::analyze(&class.name, method, &mut SourceInterpreter);
            }
        };
        for length in 0..data.len() {
            assert!(
                ClassFile::read(&data[..length], Options::default()).is_err(),
                "{name} cut at {length}"
            );
        }
        for at in 0..data.len() {
            for change in [1u8, 0x80, 0xff] {
                let mut damaged = data.clone();
                damaged[at] ^= change;
                check(&damaged);
            }
        }
    }
}
