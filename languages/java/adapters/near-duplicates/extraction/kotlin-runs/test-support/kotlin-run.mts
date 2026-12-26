import { Parser, type Node, type Tree } from 'web-tree-sitter';
import { loadGrammar } from '../../../../../../../core/tooling/tree-sitter/grammar/load-grammar.mts';
import { kotlinExtractions } from '../../../extract/kotlin/extractions.mts';
import { withReplacements } from '../../../../../../../shared/fix/recipes/extract/text.mts';
import { present } from '../../../tree/nodes.mts';

type KotlinOutcome = {
  readonly texts: readonly string[];
  readonly notes: readonly string[];
};

export type KotlinRun = (mode: 'whole' | 'partial', ...texts: string[]) => KotlinOutcome;

type Parsed = { tree: Tree; rootNode: Node; file: string; text: string };

export async function kotlinRun(): Promise<KotlinRun> {
  await Parser.init();
  const parser = new Parser();
  parser.setLanguage(await loadGrammar('kotlin'));
  function parsedOf(text: string, index: number): Parsed {
    const tree = present(parser.parse(text));
    return { tree, rootNode: tree.rootNode, file: `F${String(index)}.kt`, text };
  }
  return (mode, ...texts) => {
    const sources = texts.map((text, index) => parsedOf(text, index));
    const { fixes, notes } = kotlinExtractions(sources, { mode });
    const edits = fixes.flatMap((fix) => fix.edits);
    const changed = sources.map(({ file, text }) =>
      withReplacements(
        text,
        edits.flatMap((edit) => (edit.type === 'replace' && edit.path === file ? [edit] : [])),
      ),
    );
    for (const { tree } of sources) {
      tree.delete();
    }
    return { texts: changed, notes };
  };
}
