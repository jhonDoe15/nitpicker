//! ArchUnit's `TryCatchRecorder` over one method's code: which records a `try` block holds. A block starts at a
//! label that has a line number (a block starting at a label without one is synthetic and left out) and ends once
//! its end label is processed: at once when that label has a line number, else when ASM visits the next label.
//! A `finally` range starting at a handler is the copy for a `catch` block and is left out. Blocks still open when
//! the method ends hold nothing. A record counts as caught when a finished block with a `catch` type holds it.
use super::super::code::{Key, Kind, Record, record_of};
use super::Event;
use std::collections::{HashMap, HashSet};

struct Block {
    catches: bool,
    held: Vec<usize>,
}

#[derive(Default)]
struct Recorder {
    blocks: Vec<Block>,
    pending: HashMap<usize, HashMap<usize, usize>>,
    open: HashMap<usize, Vec<usize>>,
    handlers: HashSet<usize>,
    unlined: Option<usize>,
    active: bool,
}

impl Recorder {
    fn block(&mut self, start: usize, end: usize) -> usize {
        let count = self.blocks.len();
        let index = *self.pending.entry(start).or_default().entry(end).or_insert(count);
        if index == count {
            self.blocks.push(Block {
                catches: false,
                held: Vec::new(),
            });
        }
        self.active = true;
        index
    }

    fn label(&mut self, pc: usize, records: &mut [Record]) {
        if !self.active {
            return;
        }
        if let Some(previous) = self.unlined.take() {
            self.pending.remove(&previous);
            self.end(previous, records);
        }
        self.unlined = Some(pc);
    }

    fn line(&mut self, pc: usize, records: &mut [Record]) {
        if !self.active {
            return;
        }
        for (end, block) in self.pending.remove(&pc).unwrap_or_default() {
            let open = self.open.entry(end).or_default();
            if !open.contains(&block) {
                open.push(block);
            }
        }
        self.end(pc, records);
        self.unlined = None;
    }

    fn end(&mut self, pc: usize, records: &mut [Record]) {
        for block in self.open.remove(&pc).unwrap_or_default() {
            let block = &self.blocks[block];
            if block.catches {
                for &held in &block.held {
                    records[held].closed = true;
                }
            }
        }
        if self.pending.is_empty() && self.open.is_empty() {
            self.active = false;
        }
    }

    fn hold(&mut self, record: usize) {
        if self.active {
            for &block in self.open.values().flatten() {
                self.blocks[block].held.push(record);
            }
        }
    }
}

/// Adds the records of one method's code. `line` is ArchUnit's access line, kept from the method before (the
/// `instanceof` line starts at 0 in every method).
pub fn record(events: &[Event], origin: &Key, line: &mut usize, records: &mut Vec<Record>) {
    let mut recorder = Recorder::default();
    let mut own_line = 0;
    for event in events {
        match event {
            Event::TryCatch {
                start,
                end,
                handler,
                caught,
            } => {
                if caught.is_some() {
                    let block = recorder.block(*start, *end);
                    recorder.blocks[block].catches = true;
                } else if !recorder.handlers.contains(start) {
                    recorder.block(*start, *end);
                }
                recorder.handlers.insert(*handler);
            }
            Event::Label(pc) => recorder.label(*pc, records),
            Event::Line(pc, found) => {
                *line = *found;
                own_line = *found;
                recorder.line(*pc, records);
            }
            instruction => {
                let Some((kind, target)) = record_of(instruction) else {
                    continue;
                };
                let at = if kind == Kind::InstanceOf { own_line } else { *line };
                records.push(Record {
                    kind,
                    origin: origin.clone(),
                    target,
                    line: at,
                    closed: false,
                });
                if !matches!(kind, Kind::Lambda | Kind::InstanceOf) {
                    recorder.hold(records.len() - 1);
                }
            }
        }
    }
    if let Some(previous) = recorder.unlined.take() {
        recorder.pending.remove(&previous);
        recorder.end(previous, records);
    }
}
