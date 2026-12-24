import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { hoistFormatterFix } from '../../reuse/hoist-formatter-fix.mts';
import { insertingAtModuleTop } from '../../reuse/hoist-point.mts';
import { intlOnlyConstructed, usesOf } from '../../reuse/hoist-uses.mts';
import { fixedBy, probed } from '../../support/test-support/probe.mts';

const CONSTRUCTION = 'NewExpression';

function hoisted(code: string): (string | undefined)[] {
  return probed(code, CONSTRUCTION, (node, context) =>
    node.type === AST_NODE_TYPES.NewExpression
      ? hoistFormatterFix(context.sourceCode, node)?.name
      : undefined,
  );
}

const PRINTS =
  "export const a = 1;\nexport function f() { return new Intl.Segmenter('en').segment(a); }";

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('hoistFormatterFix', () => {
  it('names a hoisted formatter', () => {
    expect(hoisted(PRINTS)).toStrictEqual(['SEGMENTER']);
  });

  it('offers nothing on a runtime that lacks the formatter', () => {
    vi.stubGlobal('Intl', {});
    expect(hoisted(PRINTS)).toStrictEqual([undefined]);
  });

  it('offers nothing for a formatter built inside a top level try', () => {
    const code = "export const a = 1;\ntry { new Intl.Segmenter('en').segment(a); } catch {}";
    expect(hoisted(code)).toStrictEqual([undefined]);
  });
});

function topped(code: string): string | undefined {
  return fixedBy(code, 'Program', (node, context) =>
    node.type === AST_NODE_TYPES.Program
      ? insertingAtModuleTop(context.sourceCode, node, 'const X = 1;')
      : undefined,
  );
}

describe('insertingAtModuleTop', () => {
  it.each([
    ["import a from 'a';\nrun(a);", "import a from 'a';\n\nconst X = 1;\nrun(a);"],
    ["'use strict';\nrun();", "'use strict';\n\nconst X = 1;\nrun();"],
    ['run();', 'const X = 1;\n\nrun();'],
  ])('inserts into %j', (code, output) => {
    expect(topped(code)).toStrictEqual(output);
  });

  it.each([
    '',
    "run();\nimport a from 'a';",
    "import a from 'a'; // kept\nrun();",
    '// note\nrun();',
  ])('finds no safe place in %j', (code) => {
    expect(topped(code)).toBeUndefined();
  });
});

describe('usesOf', () => {
  it.each([
    ['new F().format(1);', 1],
    ['new F().format = 1;', undefined],
    ['new F().format++;', undefined],
    ['delete new F().format;', undefined],
    ['new F().other(1);', undefined],
  ])('finds the read-only uses in %s', (code, count) => {
    expect(
      probed(code, CONSTRUCTION, (node, context) => usesOf(context.sourceCode, node)?.sites.length),
    ).toStrictEqual([count]);
  });
});

describe('intlOnlyConstructed', () => {
  it.each([
    ["new Intl.Collator('en');", true],
    ["globalThis.Intl.Collator('en');", true],
    ['const i = Intl;', false],
    ['globalThis.other();', false],
    ['new globalThis.Intl.Locale.Other();', false],
  ])('judges %s', (code, only) => {
    expect(
      probed(code, 'Program', (_node, context) => intlOnlyConstructed(context.sourceCode)),
    ).toStrictEqual([only]);
  });

  it('judges a file whose runtime does not predefine globalThis', () => {
    expect(
      probed({ code: "new Intl.Collator('en');", ecmaVersion: 2015 }, 'Program', (_node, context) =>
        intlOnlyConstructed(context.sourceCode),
      ),
    ).toStrictEqual([true]);
  });
});
