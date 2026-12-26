use super::parts::{self, At, Kind, Tree};
use super::{LONGEST, MINIMUM_TOKENS, Written};
use crate::engine::source::{SourceFile, walk};
use crate::typescript::ParsedFile;
use crate::typescript::lines::LineTable;
use oxc_parser::{Kind as Lexed, Token};
use std::cell::OnceCell;
use std::collections::HashMap;
use std::ops::Range;

pub struct Source<'t> {
    pub text: &'t str,
    pub java: bool,
    pub tree: Tree,
    pub lines: LineTable,
    starts: Vec<usize>,
    hashes: Vec<u64>,
    names: OnceCell<HashMap<&'t str, Vec<At>>>,
}

const START: u64 = 0xcbf2_9ce4_8422_2325;
const STEP: u64 = 0x0100_0000_01b3;
const SPREAD: u64 = 0x9e37_79b9_7f4a_7c15;

pub fn hash(text: &str) -> u64 {
    text.bytes()
        .fold(START, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(STEP))
}

pub fn cut(text: &str, span: Range<usize>) -> &str {
    text.get(span).unwrap_or_default()
}

fn closes(text: &str) -> bool {
    matches!(text, ")" | "]" | "}" | ">")
}

pub fn lexed<'f>(file: &'f ParsedFile) -> impl Iterator<Item = &'f Token> {
    file.tokens.iter().filter(|token| token.kind() != Lexed::Eof)
}

fn template_parts(text: &str, token: &Token) -> Vec<Range<usize>> {
    let (from, to) = (token.start() as usize, token.end() as usize);
    let end = match token.kind() {
        Lexed::TemplateHead | Lexed::TemplateMiddle => to - "${".len(),
        Lexed::TemplateTail | Lexed::NoSubstitutionTemplate => to - "`".len(),
        _ => return vec![from..to],
    };
    let parts = [from..from + 1, from + 1..end, end..to];
    parts
        .into_iter()
        .filter(|part| !text[part.clone()].trim().is_empty())
        .collect()
}

pub struct Block {
    pub list: At,
    pub statements: Vec<At>,
}

impl Block {
    pub fn first(&self) -> At {
        self.statements[0]
    }

    pub fn last(&self) -> At {
        self.statements[self.statements.len() - 1]
    }
}

impl<'t> Source<'t> {
    fn new(text: &'t str, java: bool, tree: Tree, tokens: &[Range<usize>]) -> Source<'t> {
        let (mut starts, mut hashes) = (Vec::with_capacity(tokens.len()), vec![0_u64]);
        for (at, token) in tokens.iter().enumerate() {
            let written = &text[token.clone()];
            let trailing = written == "," && tokens.get(at + 1).is_some_and(|next| closes(&text[next.clone()]));
            if !trailing {
                starts.push(token.start);
                let before = hashes[hashes.len() - 1];
                hashes.push(before.wrapping_mul(SPREAD).wrapping_add(hash(written)));
            }
        }
        Source {
            text,
            java,
            tree,
            lines: LineTable::of(text),
            starts,
            hashes,
            names: OnceCell::new(),
        }
    }

    pub fn script(file: &ParsedFile<'t>) -> Source<'t> {
        let split: Vec<Range<usize>> = lexed(file).flat_map(|token| template_parts(file.text, token)).collect();
        Source::new(file.text, false, parts::script::read(file), &split)
    }

    pub fn java(file: &'t SourceFile) -> Source<'t> {
        let mut tokens: Vec<Range<usize>> = Vec::new();
        walk(file.tree.root_node(), |node| {
            let inside = tokens
                .last()
                .is_some_and(|last: &Range<usize>| node.start_byte() < last.end);
            let whole = node.child_count() == 0 || matches!(node.kind(), "string_literal" | "character_literal");
            if whole && !inside && !node.kind().ends_with("comment") && !node.byte_range().is_empty() {
                tokens.push(node.byte_range());
            }
        });
        Source::new(&file.text, true, parts::java::read(file), &tokens)
    }

    pub fn written(&self, at: At) -> &'t str {
        let part = self.tree.part(at);
        cut(self.text, part.from..part.to)
    }

    pub fn named_within(&self, name: &str, within: Range<At>) -> bool {
        let names = self.names.get_or_init(|| {
            let mut names: HashMap<&str, Vec<At>> = HashMap::new();
            for at in (0..self.tree.len()).filter(|at| self.tree.kind(*at) == Kind::Name) {
                names.entry(self.written(at)).or_default().push(at);
            }
            names
        });
        let places = names.get(name).map_or(&[][..], Vec::as_slice);
        places
            .get(places.partition_point(|at| *at < within.start))
            .is_some_and(|at| *at < within.end)
    }

    pub fn line(&self, offset: usize) -> usize {
        self.lines.line(offset as u32) as usize
    }

    pub fn column(&self, offset: usize) -> usize {
        let start = cut(self.text, 0..offset).rfind('\n').map_or(0, |at| at + 1);
        cut(self.text, start..offset).chars().count() + 1
    }

    fn span(&self, first: At, last: At) -> Range<usize> {
        let (from, to) = (self.tree.part(first).from, self.tree.part(last).to);
        self.starts.partition_point(|start| *start < from)..self.starts.partition_point(|start| *start < to)
    }

    pub fn tokens(&self, block: &Block) -> usize {
        self.span(block.first(), block.last()).len()
    }

    fn lists(&self) -> impl Iterator<Item = (At, Vec<At>)> + '_ {
        let lists = (0..self.tree.len()).filter(|at| self.tree.is(*at, &[Kind::Block, Kind::Case, Kind::Default]));
        let called = |at: &At| self.tree.above(*at).any(|up| self.tree.is(up, parts::FUNCTIONS));
        lists.filter(called).map(|list| {
            let statements = self
                .tree
                .children(list)
                .filter(|child| self.tree.kind(*child) != Kind::Test);
            (list, statements.collect())
        })
    }

    pub fn blocks(&self) -> Vec<Written> {
        let of_list = |(_, statements): (At, Vec<At>)| {
            (0..statements.len())
                .flat_map(|at| self.starting(&statements[at..]))
                .collect::<Vec<_>>()
        };
        self.lists().flat_map(of_list).collect()
    }

    /// The blocks that start with the first statement.
    fn starting(&self, statements: &[At]) -> Vec<Written> {
        let first = statements[0];
        let from = self.tree.part(first).from as u32;
        let ends = statements.iter().take(LONGEST).enumerate();
        let spans = ends.map(|(more, last)| (more, self.span(first, *last)));
        spans
            .filter(|(_, span)| span.len() >= MINIMUM_TOKENS)
            .map(|(more, span)| {
                let before = self.hashes[span.start].wrapping_mul(SPREAD.wrapping_pow(span.len() as u32));
                Written {
                    key: self.hashes[span.end].wrapping_sub(before),
                    from,
                    length: more as u8 + 1,
                }
            })
            .collect()
    }

    pub fn find(&self, wanted: &[Written]) -> Vec<Block> {
        let places: HashMap<usize, (At, Vec<At>)> = self
            .lists()
            .flat_map(|(list, held)| {
                let rest = |at: usize| held[at..].iter().take(LONGEST).copied().collect::<Vec<At>>();
                let places = (0..held.len()).map(|at| (self.tree.part(held[at]).from, (list, rest(at))));
                places.collect::<Vec<_>>()
            })
            .collect();
        let found = wanted.iter().map(|written| {
            let (list, held) = &places[&(written.from as usize)];
            Block {
                list: *list,
                statements: held[..written.length as usize].to_vec(),
            }
        });
        found.collect()
    }
}
