//! `ClassReader.readCode` for a `MethodNode`: where labels, line numbers and frames go between the instructions.
use super::frames::{StackMap, type_annotation_labels};
use super::{Code, LocalVariable, NOT_IN_LIST, Node, Operand, TryCatch, insns};
use crate::java::bytecode::class::Options;
use crate::java::bytecode::pool::{Malformed, Pool, Read};
use std::collections::HashMap;
use std::sync::Arc;

const NO_NODE: u32 = u32::MAX;

/// `ClassReader`'s labels array: which bytecode offsets have a label, and the node index of each visited label.
pub(super) struct Labels {
    nodes: Vec<Option<u32>>,
}

impl Labels {
    /// `createLabel` and `createDebugLabel`: an offset outside `0..=code length` fails as the array access does.
    pub fn create(&mut self, offset: i64) -> Read<()> {
        let slot = usize::try_from(offset)
            .ok()
            .and_then(|offset| self.nodes.get_mut(offset));
        slot.ok_or(Malformed("label outside the code"))?.get_or_insert(NO_NODE);
        Ok(())
    }

    pub fn code_length(&self) -> usize {
        self.nodes.len() - 1
    }

    /// The node index of the label at a bytecode offset. A label ASM creates but never visits (it lies inside an
    /// instruction) has none: ASM would hand out a `LabelNode` that is not in the list.
    fn node(&self, offset: u32) -> Read<u32> {
        match self.nodes.get(offset as usize) {
            Some(Some(node)) if *node != NO_NODE => Ok(*node),
            _ => Err(Malformed("label that is not at an instruction")),
        }
    }
}

/// The tables of the `Code` attributes, kept by offset until the node list exists.
#[derive(Default)]
struct Tables {
    /// `(start_pc, line)` in class-file order.
    lines: Vec<(u16, u16)>,
    /// Offset of the `LocalVariableTable` and `LocalVariableTypeTable` bodies read last.
    variables: Option<usize>,
    variable_types: Option<usize>,
    stack_map: Option<StackMap>,
}

/// The `Code` attribute whose body of `size` bytes starts at `at`.
pub(in crate::java::bytecode) fn read(pool: &Pool, at: usize, size: usize, options: Options) -> Read<Code> {
    let length = pool.length(at + 4)?;
    let start = at + 8;
    if length > size.saturating_sub(12) || length > pool.data.len().saturating_sub(start) {
        return Err(Malformed("code longer than its attribute"));
    }
    let mut code = Code {
        max_stack: pool.u2(at)?,
        max_locals: pool.u2(at + 2)?,
        ..Code::default()
    };
    let mut labels = Labels {
        nodes: vec![None; length + 1],
    };
    let mut decoded = Vec::new();
    let mut offset = 0;
    while offset < length {
        let (insn, size) = insns::decode(pool, start, offset, length)?;
        match &insn.operand {
            Operand::Jump(target) => labels.create(i64::from(*target))?,
            Operand::Switch(switch) => {
                labels.create(i64::from(switch.default))?;
                switch
                    .targets
                    .iter()
                    .try_for_each(|target| labels.create(i64::from(*target)))?;
            }
            _ => {}
        }
        decoded.push((offset, insn));
        offset += size;
    }
    let mut at = start + length;
    for _ in 0..pool.u2(at)? {
        let range = [pool.u2(at + 2)?, pool.u2(at + 4)?, pool.u2(at + 6)?].map(u32::from);
        range.iter().try_for_each(|offset| labels.create(i64::from(*offset)))?;
        let kind = pool.optional_text(pool.entry(pool.u2(at + 8)?)?)?;
        code.try_catch.push(TryCatch {
            start: range[0],
            end: range[1],
            handler: range[2],
            kind,
        });
        at += 8;
    }
    let tables = attributes(pool, at + 2, options, &mut labels)?;
    emit(pool, start, decoded, tables, options, &mut labels, &mut code)?;
    resolve(&mut code, &labels)?;
    Ok(code)
}

/// The attributes of the `Code` attribute at `at` (its `attributes_count`), with the labels they create.
fn attributes(pool: &Pool, at: usize, options: Options, labels: &mut Labels) -> Read<Tables> {
    let mut tables = Tables::default();
    let mut at_now = at + 2;
    for _ in 0..pool.u2(at)? {
        let name = pool.text(at_now)?;
        let size = pool.length(at_now + 2)?;
        let body = at_now + 6;
        match &*name {
            "LocalVariableTable" if !options.skip_debug => {
                tables.variables = Some(body);
                for entry in 0..usize::from(pool.u2(body)?) {
                    let start = i64::from(pool.u2(body + 2 + 10 * entry)?);
                    labels.create(start)?;
                    labels.create(start + i64::from(pool.u2(body + 4 + 10 * entry)?))?;
                }
            }
            "LocalVariableTypeTable" => tables.variable_types = Some(body),
            "LineNumberTable" if !options.skip_debug => {
                for entry in 0..usize::from(pool.u2(body)?) {
                    let line = (pool.u2(body + 2 + 4 * entry)?, pool.u2(body + 4 + 4 * entry)?);
                    labels.create(i64::from(line.0))?;
                    tables.lines.push(line);
                }
            }
            "RuntimeVisibleTypeAnnotations" | "RuntimeInvisibleTypeAnnotations" => {
                type_annotation_labels(pool, body, labels)?;
            }
            "StackMapTable" | "StackMap" if !options.skip_frames => {
                tables.stack_map = Some(StackMap::new(body, size, &*name == "StackMapTable"));
            }
            _ => {}
        }
        at_now = body + size;
    }
    tables.lines.sort_by_key(|(offset, _)| *offset);
    Ok(tables)
}

/// The second pass of `readCode`: for each instruction its label and lines, then its frames, then the instruction.
fn emit(
    pool: &Pool,
    start: usize,
    decoded: Vec<(usize, super::Insn)>,
    mut tables: Tables,
    options: Options,
    labels: &mut Labels,
    code: &mut Code,
) -> Read<()> {
    if let Some(map) = &tables.stack_map {
        map.uninitialized_labels(pool, start, labels)?;
    }
    let mut next_line = 0;
    for (offset, insn) in decoded {
        if labels.nodes[offset].is_some() {
            let label = code.nodes.len() as u32;
            labels.nodes[offset] = Some(label);
            code.nodes.push(Node::Label);
            while next_line < tables.lines.len() && usize::from(tables.lines[next_line].0) < offset {
                next_line += 1;
            }
            let mut lined = false;
            while !options.skip_debug
                && next_line < tables.lines.len()
                && usize::from(tables.lines[next_line].0) == offset
            {
                let line = tables.lines[next_line].1;
                lined |= line != 0;
                if lined {
                    code.nodes.push(Node::Line { line, start: label });
                }
                next_line += 1;
            }
        }
        while let Some(map) = tables
            .stack_map
            .as_mut()
            .filter(|map| map.offset == offset as i64 || map.offset == -1)
        {
            if map.offset != -1 {
                code.nodes.push(Node::Frame { kind: map.kind() });
            }
            if map.exhausted() {
                tables.stack_map = None;
            } else {
                map.advance(pool, labels)?;
            }
        }
        code.nodes.push(Node::Insn(insn));
    }
    let end = labels.code_length();
    if labels.nodes[end].is_some() {
        labels.nodes[end] = Some(code.nodes.len() as u32);
        code.nodes.push(Node::Label);
    }
    if let Some(table) = tables.variables {
        code.locals = variables(pool, table, tables.variable_types)?;
    }
    Ok(())
}

/// The `LocalVariableTable` entries; the signature comes from the last matching `LocalVariableTypeTable` entry.
fn variables(pool: &Pool, table: usize, types: Option<usize>) -> Read<Vec<LocalVariable>> {
    let mut found = Vec::new();
    let mut typed = HashMap::new();
    for entry in 0..types.map_or(Ok(0), |types| pool.u2(types))? {
        let at = types.unwrap_or(0) + 2 + 10 * usize::from(entry);
        typed.insert((pool.u2(at)?, pool.u2(at + 8)?), at);
    }
    for entry in 0..usize::from(pool.u2(table)?) {
        let at = table + 2 + 10 * entry;
        let (start, index) = (pool.u2(at)?, pool.u2(at + 8)?);
        let signature = match typed.get(&(start, index)) {
            Some(typed) => pool.optional_text(typed + 6)?,
            None => None,
        };
        let end = u32::from(start) + u32::from(pool.u2(at + 2)?);
        let (name, desc) = (pool.text(at + 4)?, pool.text(at + 6)?);
        found.push(LocalVariable {
            name,
            desc,
            signature,
            start: u32::from(start),
            end,
            index,
        });
    }
    Ok(found)
}

/// Replaces the bytecode offsets of jump targets, exception ranges and variable ranges by node indices.
fn resolve(code: &mut Code, labels: &Labels) -> Read<()> {
    for node in &mut code.nodes {
        match node {
            Node::Insn(super::Insn {
                operand: Operand::Jump(target),
                ..
            }) => *target = labels.node(*target)?,
            Node::Insn(super::Insn {
                operand: Operand::Switch(switch),
                ..
            }) => {
                let switch = Arc::get_mut(switch).ok_or(Malformed("shared switch"))?;
                switch.default = labels.node(switch.default)?;
                for target in &mut switch.targets {
                    *target = labels.node(*target)?;
                }
            }
            _ => {}
        }
    }
    for block in &mut code.try_catch {
        (block.start, block.end, block.handler) = (
            labels.node(block.start)?,
            labels.node(block.end)?,
            labels.node(block.handler)?,
        );
    }
    for local in &mut code.locals {
        local.start = labels.node(local.start).unwrap_or(NOT_IN_LIST);
        local.end = labels.node(local.end).unwrap_or(NOT_IN_LIST);
    }
    Ok(())
}
