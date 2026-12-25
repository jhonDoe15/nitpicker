import { readFileSync } from 'node:fs';
import { Parser } from 'web-tree-sitter';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';
import { fileRequest as untypedFileRequest } from '../../../../shared/near-duplicates/trees-request.mts';
import { loadGrammar } from '../../../../core/tooling/tree-sitter/grammar/load-grammar.mts';
import { goProjectUnits } from './project-units.mts';

const fileRequest: (value: unknown) => { root: string; files: string[] } = untypedFileRequest;

function sourceOf(root: string, file: string): { file: string; text: string } {
  return { file, text: readFileSync(insideFolder(root, file, 'The Go file'), 'utf8') };
}

async function main(): Promise<unknown> {
  const { root, files } = fileRequest(JSON.parse(readFileSync(0, 'utf8')));
  await Parser.init();
  const parser = new Parser();
  parser.setLanguage(await loadGrammar('go'));
  return goProjectUnits(
    parser,
    files.map((file) => sourceOf(root, file)),
  );
}

process.stdout.write(JSON.stringify(await main()));
