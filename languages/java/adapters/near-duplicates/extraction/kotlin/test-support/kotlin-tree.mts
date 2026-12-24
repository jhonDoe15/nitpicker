import { Parser, type Node } from 'web-tree-sitter';
import { loadGrammar } from '../../../../../../../core/tooling/tree-sitter/grammar/load-grammar.mts';
import { descendants } from '../../../extract/syntax.mts';
import { present } from '../../../tree/nodes.mts';

export type KotlinTree = (text: string) => Node;

export async function kotlinTree(): Promise<KotlinTree> {
  await Parser.init();
  const parser = new Parser();
  parser.setLanguage(await loadGrammar('kotlin'));
  return (text) => present(parser.parse(text)).rootNode;
}

export function functionsIn(root: Node): Node[] {
  return descendants(root).filter(({ type }) => type === 'function_declaration');
}

export function identifiersIn(root: Node): Node[] {
  return inSourceOrder(descendants(root).filter(({ type }) => type === 'identifier'));
}

export function inSourceOrder(nodes: readonly Node[]): Node[] {
  return nodes.toSorted((left, right) => left.startIndex - right.startIndex);
}
