import { existsSync, readFileSync } from 'node:fs';
import { type Node, Parser } from 'web-tree-sitter';
import { fileRequest } from '../../../../shared/near-duplicates/trees-request.mts';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';
import { loadGrammar } from '../grammar/load-grammar.mts';
import { goSpans } from './go-spans.mts';
import type { TreeSpan } from './node-spans.mts';

function spansOf(parser: Parser, source: string, spans: (root: Node) => TreeSpan[]): TreeSpan[] {
  const tree = parser.parse(existsSync(source) ? readFileSync(source, 'utf8') : '');
  return tree === null ? [] : spans(tree.rootNode);
}

async function main(): Promise<unknown> {
  const request: unknown = JSON.parse(readFileSync(0, 'utf8'));
  const { root, files } = fileRequest(request);
  await Parser.init();
  const parser = new Parser();
  parser.setLanguage(await loadGrammar('go'));
  return files.flatMap((file) =>
    spansOf(parser, insideFolder(root, file, 'The source file'), goSpans).map((span) => ({
      file,
      ...span,
    })),
  );
}

process.stdout.write(JSON.stringify(await main()));
