import { describe, expect, it } from 'vitest';
import { isReadOnlyResult, isStoredResult, type ResultKind } from '../result-uses.mts';
import { probed, type ProbeContext } from '../../../support/test-support/probe.mts';
import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';

function onDeclarator<Value>(
  code: string,
  read: (context: ProbeContext, declarator: TSESTree.VariableDeclarator) => Value,
): (Value | undefined)[] {
  return probed(code, 'VariableDeclarator:exit', (node, context) =>
    node.type === AST_NODE_TYPES.VariableDeclarator &&
    context.sourceCode.getText(node).endsWith('load()')
      ? read(context, node)
      : undefined,
  ).filter((value) => value !== undefined);
}

function readOnly(use: string, kind: ResultKind = 'row'): boolean | undefined {
  const [found] = onDeclarator(`const u = load(); ${use}`, (context, declarator) =>
    isReadOnlyResult(context, declarator, kind),
  );
  return found;
}

describe('isReadOnlyResult', () => {
  it.each([
    'u.tags.join(",");',
    'out.push(u);',
    'if (u) {}',
    'u ? 1 : 2;',
    'if (u.name && ready) {}',
    'const n = u.name || "x";',
    'typeof u;',
    '!u.name;',
    'u.count + 1;',
    '`${u.name}`;',
    '[...u.tags];',
    'u.tags.filter((t) => t.ok);',
    'u.tags.filter(function (t) { return t; });',
    'u.tags.includes(1);',
  ])('allows %s', (use) => {
    expect(readOnly(use, use.startsWith('u.tags.') ? 'row' : 'list')).toStrictEqual(true);
  });

  it.each([
    'u.name = 1;',
    'u.count++;',
    'delete u.name;',
    'for (u.name of names) {}',
    'for (u.name in names) {}',
    'u();',
    'u.save();',
    'u.tags.push(1);',
    'u.tags.join(sep);',
    'u.tags.map((t) => (t.n = 1));',
    'u.tags.map((t) => t.n++);',
    'u.tags.map((t) => delete t.n);',
    'u.tags.map((t) => t.list.push(1));',
    'run(u);',
    'u.name;',
    'u.name ? 1 : 2 ? u : 3; save(u);',
    'const alias = u;',
    '() => u.name;',
  ])('refuses %s', (use) => {
    expect(readOnly(use)).toStrictEqual(false);
  });

  it('allows a list method only on a list', () => {
    expect([readOnly('u.map((t) => 1);', 'list'), readOnly('u.map((t) => 1);')]).toStrictEqual([
      true,
      false,
    ]);
  });

  it('refuses a result bound to a pattern', () => {
    expect(
      onDeclarator('const { a } = load();', (context, declarator) =>
        isReadOnlyResult(context, declarator, 'row'),
      ),
    ).toStrictEqual([false]);
  });
});

describe('isStoredResult', () => {
  it.each([
    ['const u = load(); out.push(u);', true],
    ['const u = load(); (ready ? a : b)(u);', false],
    ['const u = load(); use(u);', false],
    ['const u = load(); u.push(1);', false],
    ['const {} = load();', false],
  ])('judges %s', (code, stored) => {
    expect(onDeclarator(code, isStoredResult)).toStrictEqual([stored]);
  });
});
