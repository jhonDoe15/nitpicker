import { Parser, type Node } from 'web-tree-sitter';
import { descendants } from '../../extract/syntax.mts';
import { present } from '../../tree/nodes.mts';
import { loadGrammar } from '../../../../../../core/tooling/tree-sitter/grammar/load-grammar.mts';

type JavaParsing = {
  readonly parseJava: (text: string) => Node;
  readonly parseTree: (text: string) => ReturnType<Parser['parse']>;
};

export async function javaParsing(): Promise<JavaParsing> {
  await Parser.init();
  const parser = new Parser();
  parser.setLanguage(await loadGrammar('java'));
  return {
    parseJava: (text) => present(parser.parse(text)).rootNode,
    parseTree: (text) => parser.parse(text),
  };
}

export function nodesOf(root: Node, type: string, text?: string): Node[] {
  return descendants(root).filter(
    (node) => node.type === type && (text === undefined || node.text === text),
  );
}

export function nodeOf(root: Node, type: string, text?: string): Node {
  return present(nodesOf(root, type, text)[0]);
}
