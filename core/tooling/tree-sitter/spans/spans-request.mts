import { readFileSync } from 'node:fs';
import { type Node, Parser } from 'web-tree-sitter';
import { present } from '../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import { fileRequest } from '../../../../shared/near-duplicates/trees-request.mts';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { loadGrammar } from '../grammar/load-grammar.mts';
import { goSpans } from './go-spans.mts';
import { kotlinSpans } from './kotlin-spans.mts';
import type { TreeSpan } from './node-spans.mts';

const READERS = { go: goSpans, kotlin: kotlinSpans };

function spansOf(parser: Parser, source: string, spans: (root: Node) => TreeSpan[]): TreeSpan[] {
  const tree = present(parser.parse(readFileSync(source, 'utf8')));
  try {
    return spans(tree.rootNode);
  } finally {
    tree.delete();
  }
}

function orNone(read: () => TreeSpan[]): TreeSpan[] {
  try {
    return read();
  } catch {
    return [];
  }
}

export async function requestedSpans(request: unknown): Promise<unknown[]> {
  const { root, files } = fileRequest(request);
  const grammar = fieldOf(request, 'grammar') === 'go' ? 'go' : 'kotlin';
  await Parser.init();
  const parser = new Parser();
  parser.setLanguage(await loadGrammar(grammar));
  return files.flatMap((file) =>
    orNone(() =>
      spansOf(parser, insideFolder(root, file, 'The source file'), READERS[grammar]),
    ).map((span) => ({ file, ...span })),
  );
}
