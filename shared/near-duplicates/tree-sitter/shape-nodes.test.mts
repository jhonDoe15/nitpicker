import { Parser, type Node } from 'web-tree-sitter';
import { describe, expect, it } from 'vitest';
import { loadGrammar } from '../../../core/tooling/tree-sitter/grammar/load-grammar.mts';
import { labelledAt, present } from './shape-nodes.mts';

async function javaParser(): Promise<Parser> {
  await Parser.init();
  const parser = new Parser();
  parser.setLanguage(await loadGrammar('java'));
  return parser;
}

const parsing = javaParser();

async function breakNodeOf(statement: string): Promise<Node> {
  const parser = await parsing;
  const tree = present(
    parser.parse(`class A { void f() { outer: while (true) { ${statement} } } }`),
  );
  return present(tree.rootNode.descendantsOfType('break_statement')[0]);
}

describe('present', () => {
  it('refuses a missing syntax node', () => {
    expect(() => present(undefined)).toThrow(
      new TypeError('A syntax node the grammar guarantees is missing'),
    );
  });

  it('returns what the grammar gave', () => {
    expect(present('node')).toBe('node');
  });
});

describe('labelledAt', () => {
  it('keeps the label of a labelled jump', async () => {
    const source = await breakNodeOf('break outer;');

    expect(labelledAt('break', source, source.namedChildren[0] ?? undefined)).toEqual({
      kind: 'break',
      value: 'outer',
      children: [],
      start: 1,
      end: 1,
    });
  });

  it('leaves the value out of a jump without a label', async () => {
    expect(labelledAt('break', await breakNodeOf('break;'), undefined)).toEqual({
      kind: 'break',
      children: [],
      start: 1,
      end: 1,
    });
  });
});
