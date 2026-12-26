use crate::stated::blocks::source::{Block, Source};
use crate::stated::hooks;
use crate::typescript::ParsedFile;
use oxc_semantic::SemanticBuilder;

pub fn meaning(file: &ParsedFile, source: &Source, blocks: &[Block]) -> Vec<Option<Vec<String>>> {
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(file.program)
        .semantic;
    let (names, _) = hooks::names(file, &semantic);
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
