import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { Linter } from 'eslint';
import tseslint from 'typescript-eslint';
import type { TSESLint } from '@typescript-eslint/utils';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { guardedEntries } from './guarded-plugins.mts';
import { demoted, keptFix, unfixed, type Guard } from './guard-types.mts';

type Messages = 'shout';

const shout: TSESLint.RuleModule<Messages> = {
  meta: {
    type: 'suggestion',
    fixable: 'code',
    schema: [],
    messages: { shout: 'Write {{ name }} in capitals.' },
  },
  create(context) {
    return {
      Identifier(node) {
        if (node.name !== node.name.toUpperCase()) {
          context.report({
            node,
            messageId: 'shout',
            data: { name: node.name },
            fix: (fixer) => fixer.replaceText(node, node.name.toUpperCase()),
          });
        }
      },
    };
  },
};

function plugin(): object {
  return { meta: { name: 'demo' }, rules: { shout } };
}

function byName(): Guard {
  return (descriptor, context) => {
    const text = context.sourceCode.getText().slice(0, 1);
    if (text === 'k') {
      return keptFix(descriptor);
    }
    return text === 'd' ? demoted(descriptor) : unfixed(descriptor);
  };
}

const TABLE = { demo: { shout: { status: 'automatic' as const, guard: byName() } } };

function lint(text: string, original = plugin()) {
  const entries = guardedEntries(
    [
      { files: ['**/*.js'], plugins: { demo: original } },
      {
        files: ['**/*.js'],
        plugins: { demo: original },
        rules: { 'demo/shout': 'error' as const },
      },
    ],
    TABLE,
  );
  const linter = new Linter({ configType: 'flat' });
  const fixed = linter.verifyAndFix(text, entries, { filename: 'a.js' });
  const messages = linter.verify(text, entries, { filename: 'a.js' });
  return {
    output: fixed.output,
    suggestions: messages.map(({ suggestions }) => suggestions?.length ?? 0),
  };
}

function demoOf(entry: Readonly<Record<string, unknown>> | undefined): unknown {
  const plugins: unknown = entry?.['plugins'];
  const demo: unknown = Reflect.get(Object(plugins), 'demo');
  return demo;
}

describe('guarded upstream fixes', () => {
  it.each([
    ['keeps the fix the guard keeps', 'kept;\n', 'KEPT;\n', 0],
    ['moves the fix the guard demotes to a single suggestion', 'demoted;\n', 'demoted;\n', 1],
    ['drops the fix the guard drops and keeps the report', 'removed;\n', 'removed;\n', 0],
  ])('%s', (_name, text, output, suggestions) => {
    expect(lint(text)).toEqual({ output, suggestions: [suggestions] });
  });

  it('gives every entry the same guarded copy of a plugin', () => {
    const original = plugin();
    const [first, second] = guardedEntries(
      [{ plugins: { demo: original } }, { plugins: { demo: original } }],
      TABLE,
    );
    const copy = demoOf(first);

    expect(demoOf(second)).toBe(copy);
    expect(copy).not.toBe(original);
  });

  it.each([
    ['has no rules', { meta: { name: 'demo' } }],
    ['does not have the guarded rule', { rules: {} }],
  ])('keeps the rules of a plugin that %s', (_case, original) => {
    const [entry] = guardedEntries([{ plugins: { demo: original } }], TABLE);

    expect(demoOf(entry)).toStrictEqual({ rules: undefined, ...original });
  });

  it('leaves the plugins of other namespaces and entries without plugins alone', () => {
    const other = plugin();
    expect(guardedEntries([{ plugins: { other } }, { rules: {} }], TABLE)).toEqual([
      { plugins: { other } },
      { rules: {} },
    ]);
  });
});

describe('guarded prefer-includes fix', () => {
  let root: string;
  beforeEach(() => {
    root = mkdtempSync(path.join(tmpdir(), 'guarded-includes-'));
    mkdirSync(path.join(root, 'src'));
    writeFileSync(
      path.join(root, 'tsconfig.json'),
      JSON.stringify({
        compilerOptions: { strict: true, target: 'ES2022', types: [], lib: ['ES2022'] },
        include: ['src'],
      }),
    );
  });
  afterEach(() => {
    rmSync(root, { recursive: true, force: true });
  });

  function suggestions(code: string): number[] {
    const entries = guardedEntries([
      {
        files: ['**/*.ts'],
        languageOptions: {
          parser: tseslint.parser,
          parserOptions: { projectService: true, tsconfigRootDir: root },
        },
        plugins: { '@typescript-eslint': tseslint.plugin },
        rules: { '@typescript-eslint/prefer-includes': 'error' as const },
      },
    ]);
    const file = path.join(root, 'src', 'a.ts');
    writeFileSync(file, code);
    const linter = new Linter({ configType: 'flat', cwd: root });
    return linter
      .verify(code, entries, { filename: file })
      .map(({ suggestions: found }) => found?.length ?? 0);
  }

  it('keeps no fix for a union search value that is not the same under both methods', () => {
    const code =
      'export function has(v: readonly (string | undefined)[], x: string | undefined) {\n  return v.indexOf(x) !== -1;\n}\n';
    expect(suggestions(code)).toEqual([1]);
  });

  it('keeps the fix for a plain string search over a string', () => {
    const code = 'export function has(t: string, p: string) {\n  return t.indexOf(p) !== -1;\n}\n';
    expect(suggestions(code)).toEqual([0]);
  });
});
