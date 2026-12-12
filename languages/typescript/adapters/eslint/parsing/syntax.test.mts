import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../../typed/typescript-program.mts';
import {
  commentAt,
  enclosingFunctionHash,
  enclosingSymbol,
  eslintNodeType,
  findReportedNode,
  findStartedNode,
  scriptKind,
  stableSyntaxAnchor,
  syntaxFingerprint,
} from '../syntax.mts';

const ts = typescriptApi();

function parse(text: string) {
  return ts.createSourceFile('a.ts', text, ts.ScriptTarget.Latest, true);
}

function nodeAt(text: string, needle: string) {
  return findStartedNode(parse(text), text.indexOf(needle));
}

describe('comment extraction', () => {
  it('ignores positions that do not start a comment', () => {
    expect(commentAt('a b', 0, undefined)).toBeUndefined();
  });

  it('uses an explicit end position', () => {
    expect(commentAt('// abc\nx', 0, 4)).toBe('// a');
  });

  it('reads line comments with and without a trailing newline', () => {
    expect([commentAt('// abc\nx', 0, undefined), commentAt('// abc', 0, undefined)]).toEqual([
      '// abc',
      '// abc',
    ]);
  });

  it('reads terminated and unterminated block comments', () => {
    expect([commentAt('/* a */ x', 0, 0), commentAt('/* a', 0, undefined)]).toEqual([
      '/* a */',
      '/* a',
    ]);
  });
});

describe('node lookup', () => {
  it('finds the exact reported node or the deepest containing node', () => {
    const text = 'const value = 1;';
    const sourceFile = parse(text);
    const start = text.indexOf('value');
    const exact = findReportedNode(sourceFile, start, start + 5);
    const deepest = findReportedNode(sourceFile, start, start + 2);
    const bare = findReportedNode(sourceFile, start, undefined);
    expect([exact.getText(), deepest.getText(), bare.getText()]).toEqual([
      'value',
      'value',
      'value',
    ]);
  });

  it('falls back to the source file outside every node', () => {
    const sourceFile = parse('const a = 1;');
    expect(findReportedNode(sourceFile, 500, undefined)).toBe(sourceFile);
  });
});

describe('node classification', () => {
  it('maps node kinds to ESLint types', () => {
    const text = 'class A { b = 1; static { } }\nconst c = 1;';
    const sourceFile = parse(text);
    const types = [
      sourceFile,
      nodeAt(text, 'b = 1').parent,
      nodeAt(text, 'static'),
      nodeAt(text, 'c = 1').parent,
      nodeAt(text, 'class'),
    ].map(eslintNodeType);
    expect(types).toEqual([
      'Program',
      'PropertyDefinition',
      'StaticBlock',
      'VariableDeclarator',
      'ClassDeclaration',
    ]);
  });

  it('anchors arrow tokens on their arrow function', () => {
    const text = 'const f = (a) => a;';
    const arrow = nodeAt(text, '=>');
    const anchor = stableSyntaxAnchor(arrow);
    expect([ts.SyntaxKind[arrow.kind], ts.SyntaxKind[anchor.kind]]).toEqual([
      'EqualsGreaterThanToken',
      'ArrowFunction',
    ]);
    const plain = nodeAt(text, 'f =');
    expect(stableSyntaxAnchor(plain)).toBe(plain);
  });

  it('keeps arrow tokens outside arrow functions unchanged', () => {
    const text = 'type F = () => void;';
    const arrow = nodeAt(text, '=>');
    expect(stableSyntaxAnchor(arrow)).toBe(arrow);
  });
});

describe('symbols and fingerprints', () => {
  const text = [
    'class Box {',
    '  constructor() { this.x = 1; }',
    '  get size() { return 1; }',
    '  set size(v) { this.x = v; }',
    '  run() { return 2; }',
    '}',
    'const holder = { member: () => 3, plain: 4, nested: { deep: function () { return 5; } } };',
  ].join('\n');

  it('names enclosing declarations from outermost to innermost', () => {
    expect([
      enclosingSymbol(nodeAt(text, 'return 2')),
      enclosingSymbol(nodeAt(text, 'this.x = 1')),
      enclosingSymbol(nodeAt(text, 'return 1')),
      enclosingSymbol(nodeAt(text, 'this.x = v')),
      enclosingSymbol(nodeAt(text, '3')),
      enclosingSymbol(nodeAt(text, '4')),
      enclosingSymbol(nodeAt(text, 'return 5')),
      enclosingSymbol(nodeAt(text, 'class')),
    ]).toEqual([
      'Box.run',
      'Box.constructor',
      'Box.size',
      'Box.size',
      'holder.member',
      'holder',
      'holder.nested.deep',
      'Box',
    ]);
  });

  it('has no symbol outside declarations', () => {
    expect(enclosingSymbol(nodeAt('foo();', 'foo'))).toBeUndefined();
  });

  it('hashes the enclosing function without its name', () => {
    const hash = enclosingFunctionHash(nodeAt(text, 'return 2'), 'run');
    expect(hash).toBe(enclosingFunctionHash(nodeAt(text, 'return 2'), 'run'));
    expect(enclosingFunctionHash(nodeAt(text, 'return 2'), undefined)).toBeUndefined();
    expect(enclosingFunctionHash(nodeAt('foo();', 'foo'), 'run')).toBeUndefined();
  });

  it('fingerprints programs, functions and plain nodes', () => {
    const functionNode = nodeAt('function f(a) { return a; }', 'function');
    const alike = nodeAt('function f(a) { return 1; }', 'function');
    expect(syntaxFingerprint(parse(text), 'Program')).toBe('program');
    expect(syntaxFingerprint(functionNode, 'FunctionDeclaration')).toBe(
      syntaxFingerprint(alike, 'FunctionDeclaration'),
    );
    expect(syntaxFingerprint(nodeAt('x + 1', '1'), 'NumericLiteral')).toMatch(/^[0-9a-f]{24}$/u);
  });
});

describe('script kinds', () => {
  it('derives the script kind from the extension', () => {
    expect(
      ['a.tsx', 'a.jsx', 'a.js', 'a.mjs', 'a.cjs', 'a.ts'].map(
        (name) => ts.ScriptKind[scriptKind(name)],
      ),
    ).toEqual(['TSX', 'JSX', 'JS', 'JS', 'JS', 'TS']);
  });
});
