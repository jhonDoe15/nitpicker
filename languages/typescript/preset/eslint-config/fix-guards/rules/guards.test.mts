import path from 'node:path';
import { Linter } from 'eslint';
import tseslint from 'typescript-eslint';
import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { useTemporaryProjects } from '../../../test-support/temporary-projects.mts';
import { guardedEntries } from '../guarded-plugins.mts';
import { demoted, reportedNode, type FixGuard } from '../guard-types.mts';
import { PREFER_FIND } from './prefer-find.mts';
import { PREFER_INCLUDES } from './prefer-includes.mts';
import { REQUIRE_AWAIT } from './require-await.mts';

const { projectWith: project } = useTemporaryProjects('nitpicker-fix-guards-');

const TSCONFIG = JSON.stringify({
  compilerOptions: { strict: true, target: 'ES2022', types: [], lib: ['ES2022'] },
  include: ['src'],
});

type Demo = { readonly guard: FixGuard; readonly messageId?: 'preferIncludes' };

function lint(code: string, plugin: string, rule: string, demo?: Demo) {
  const root = project({ 'tsconfig.json': TSCONFIG, 'src/a.ts': code });
  const loaded: object =
    demo === undefined
      ? tseslint.plugin
      : { rules: { report: reporting(demo.messageId ?? 'other') } };
  const entries = guardedEntries(
    [
      {
        files: ['**/*.ts'],
        languageOptions: {
          parser: tseslint.parser,
          parserOptions: { projectService: true, tsconfigRootDir: root },
        },
        plugins: { [plugin]: loaded },
        rules: { [`${plugin}/${rule}`]: 'error' as const },
      },
    ],
    demo === undefined ? undefined : { demo: { report: demo.guard } },
  );
  return new Linter({ configType: 'flat', cwd: root })
    .verify(code, entries, { filename: path.join(root, 'src', 'a.ts') })
    .map(({ fix, suggestions }) => ({
      fixed: fix !== undefined,
      suggestions: suggestions?.length ?? 0,
    }));
}

const upstream = (code: string, rule: string) => lint(code, '@typescript-eslint', rule);

function reporting(messageId: 'other' | 'preferIncludes') {
  const rule: TSESLint.RuleModule<'other' | 'preferIncludes'> = {
    meta: {
      type: 'problem',
      fixable: 'code',
      schema: [],
      messages: { other: 'Other.', preferIncludes: 'Includes.' },
    },
    create(context) {
      return {
        DebuggerStatement(node: TSESTree.DebuggerStatement) {
          context.report({ node, messageId, fix: (fixer) => fixer.remove(node) });
        },
      };
    },
  };
  return rule;
}

const FIXED = [{ fixed: true, suggestions: 0 }];
const SUGGESTED = [{ fixed: false, suggestions: 1 }];
const BARE = [{ fixed: false, suggestions: 0 }];

describe('a guard given a report it does not know', () => {
  it.each([
    ['prefer-find', PREFER_FIND],
    ['prefer-includes', PREFER_INCLUDES],
    ['require-await', REQUIRE_AWAIT],
  ])('keeps the fix for %s', (_rule, guard) => {
    expect(lint('debugger;\n', 'demo', 'report', { guard })).toEqual(FIXED);
  });

  it('demotes a fix on a preferIncludes report that compares nothing', () => {
    const demo = { guard: PREFER_INCLUDES, messageId: 'preferIncludes' } as const;

    expect(lint('debugger;\n', 'demo', 'report', demo)).toEqual(SUGGESTED);
  });

  it('returns a report without a node or a fix as it is', () => {
    const descriptor = { loc: { line: 1, column: 0 }, messageId: 'other' };

    expect([demoted(descriptor), reportedNode(descriptor, 'other')]).toStrictEqual([
      descriptor,
      undefined,
    ]);
  });
});

const ITEMS = 'declare const items: { size: number; tags: string[]; loose: any }[];\n';

describe('the prefer-find guard', () => {
  it.each([
    ['a comparison', 'items.filter((item) => item.size > 1)[0];', 1],
    ['Boolean', 'items.filter(Boolean)[0];', 1],
    ['a computed filter', "items['filter']((item) => item.size > 1)[0];", 1],
    ['a receiver returned by a call', 'const all = () => items;\nall().filter(Boolean)[0];', 1],
    ['an element of a typed array', "items.filter((item) => item.tags[0] === 'a')[0];", 1],
    ['a property of an any value', 'items.filter((item) => item.loose.name)[0];', 0],
    ['a named predicate', 'declare const big: () => boolean;\nitems.filter(big)[0];', 0],
    ['an async predicate', 'items.filter(async (item) => item.size)[0];', 0],
  ])('judges a filter with %s', (_case, code, suggestions) => {
    expect(upstream(`${ITEMS}${code}\n`, 'prefer-find')).toEqual([{ fixed: false, suggestions }]);
  });
});

const has = (signature: string, expression: string) =>
  `export function has(${signature}) {\n  return ${expression};\n}\n`;

describe('the prefer-includes guard', () => {
  it.each([
    ['a regular expression test', has('s: string', '/bar/.test(s)'), FIXED],
    ['an optional chain', has('s?: string', "s?.indexOf('a') !== -1"), BARE],
    ['a spread search value', has('t: string, p: [string]', 't.indexOf(...p) !== -1'), SUGGESTED],
  ])('judges %s', (_case, code, outcome) => {
    expect(upstream(code, 'prefer-includes')).toEqual(outcome);
  });
});

const ONE = 'async function one() {\n  return 1;\n}\n';
const AWAITED = 'export async function use() {\n  await one();\n}\n';

describe('the require-await guard', () => {
  it.each([
    ['awaited', `${ONE}${AWAITED}`, SUGGESTED],
    [
      'awaited, with a function in it that throws',
      `async function one() {\n  return () => {\n    throw new Error();\n  };\n}\n${AWAITED}`,
      SUGGESTED,
    ],
    [
      'returned from an async function',
      `${ONE}export async function use() {\n  return one();\n}\n`,
      SUGGESTED,
    ],
    ['the body of an async arrow', `${ONE}export const use = async () => one();\n`, SUGGESTED],
    ['returned from a plain function', `${ONE}export function use() {\n  return one();\n}\n`, BARE],
    [
      'returned inside try',
      `${ONE}export async function use() {\n  try {\n    return one();\n  } catch {\n    return 0;\n  }\n}\n`,
      BARE,
    ],
    ['returned outside any function', `${ONE}return one();\n`, BARE],
    ['passed on uncalled', `${ONE}export const use = [one];\n`, BARE],
    ['left as a promise', `${ONE}void one();\n`, BARE],
    ['returned at the top level', `${ONE}return one();\n`, BARE],
    ['an awaited arrow', `const two = async () => 2;\nawait two();\n`, SUGGESTED],
    [
      'an annotated arrow',
      `const two: () => Promise<number> = async () => 2;\nawait two();\n`,
      BARE,
    ],
    ['an anonymous default export', 'export default async function () {\n  return 1;\n}\n', BARE],
  ])('judges a function that is %s', (_case, code, outcome) => {
    expect(upstream(code, 'require-await')).toEqual(outcome);
  });
});
