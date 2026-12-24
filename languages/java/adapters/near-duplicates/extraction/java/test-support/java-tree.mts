import { Parser, type Node } from 'web-tree-sitter';
import { loadGrammar } from '../../../../../../../core/tooling/tree-sitter/grammar/load-grammar.mts';
import { METHOD, descendants, namedChildren, required } from '../../../extract/syntax.mts';
import { present } from '../../../tree/nodes.mts';

export type JavaTree = (text: string) => Node;

export async function javaTree(): Promise<JavaTree> {
  await Parser.init();
  const parser = new Parser();
  parser.setLanguage(await loadGrammar('java'));
  return (text) => present(parser.parse(text)).rootNode;
}

export function methodsIn(root: Node): Node[] {
  return descendants(root).filter(({ type }) => type === METHOD);
}

export function statementsIn(method: Node): Node[] {
  return namedChildren(required(method, 'body'));
}

export function inSourceOrder(nodes: readonly Node[]): Node[] {
  return nodes.toSorted((left, right) => left.startIndex - right.startIndex);
}
