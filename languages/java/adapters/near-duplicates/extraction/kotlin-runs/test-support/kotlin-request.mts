import { Parser } from 'web-tree-sitter';
import { loadGrammar } from '../../../../../../../core/tooling/tree-sitter/grammar/load-grammar.mts';
import type { KotlinRequest } from '../../../extract/kotlin/request.mts';
import { descendants, pairOf } from '../../../extract/syntax.mts';
import { present } from '../../../tree/nodes.mts';

type Lines = readonly (readonly [number, number])[];
export type KotlinParse = (
  first: string,
  second: string,
  engineHoles: number,
) => (spans: { readonly runs: Lines }) => KotlinRequest;

export async function kotlinParsed(): Promise<KotlinParse> {
  await Parser.init();
  const parser = new Parser();
  parser.setLanguage(await loadGrammar('kotlin'));
  return (first, second, engineHoles) => {
    const text = `${first}\n\n${second}\n`;
    const root = present(parser.parse(text)).rootNode;
    const methods = pairOf(descendants(root).filter(({ type }) => type === 'function_declaration'));
    return ({ runs }) => ({
      methods,
      runs: runs.map(([start, end]) => ({ start, end })),
      label: 'Demo.copy',
      engineHoles,
      root,
      text,
      claimed: new Set<string>(),
    });
  };
}
