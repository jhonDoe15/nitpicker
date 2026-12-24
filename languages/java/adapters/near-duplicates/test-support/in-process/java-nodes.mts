import { Parser, type Node } from 'web-tree-sitter';
import { descendants } from '../../extract/syntax.mts';
import { present } from '../../tree/nodes.mts';
import { loadGrammar } from '../../../../../../core/tooling/tree-sitter/grammar/load-grammar.mts';

await Parser.init();
const parser = new Parser();
parser.setLanguage(await loadGrammar('java'));

export function parseJava(text: string): Node {
  return present(parser.parse(text)).rootNode;
}

export function parseTree(text: string): ReturnType<Parser['parse']> {
  return parser.parse(text);
}

export function nodesOf(root: Node, type: string, text?: string): Node[] {
  return descendants(root).filter(
    (node) => node.type === type && (text === undefined || node.text === text),
  );
}

export function nodeOf(root: Node, type: string, text?: string): Node {
  return present(nodesOf(root, type, text)[0]);
}
