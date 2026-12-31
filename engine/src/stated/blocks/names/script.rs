use crate::stated::blocks::source::{Block, Source};
use crate::stated::hooks;
use crate::typescript::ParsedFile;
use crate::typescript::support::nodes::Nodes;

pub fn meaning(path: &str, file: &ParsedFile, source: &Source, blocks: &[Block]) -> Vec<Option<Vec<String>>> {
    let (names, _) = hooks::names(path, file, &Nodes::of(file.program).semantic);
    let of = |block: &Block| {
        let (from, to) = (
            source.tree.part(block.first()).from as u32,
            source.tree.part(block.last()).to as u32,
        );
        let used = names
            .uses
            .range(from..to)
            .filter_map(|(_, symbol)| names.modules.get(symbol).cloned());
        Some(used.collect())
    };
    blocks.iter().map(of).collect()
}
