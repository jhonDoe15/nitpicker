import { rmSync } from 'node:fs';
import { Linter, type Rule } from 'eslint';
import { afterAll, describe, expect, it } from 'vitest';
import {
  createProject,
  lintProject,
  presetModule,
} from '../../../../adapters/oxlint/test-support/oxlint-project.mts';
import { regexpPlugin } from '../regexp-plugin.mts';
import { withWholeCharacters } from './whole-characters.mts';

const RULES = {
  'regexp/no-useless-quantifier': 'error',
  'regexp/no-misleading-unicode-character': 'error',
  'regexp/no-useless-escape': 'error',
  'regexp/no-useless-flag': 'error',
} as const;
const CONFIG = { plugins: { regexp: regexpPlugin }, rules: RULES };
const HALVED = String.raw`new RegExp("😀{1,1}x{1,1}");
new RegExp("[😀]");
"a".search(/a/g);
`;
const POLICY = `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};
import { regexpPlugin } from ${presetModule('eslint-config/regexp/regexp-plugin.mjs')};

export default [
  {
    files: ['src/**/*.ts'],
    languageOptions: { parser: tseslint.parser },
    plugins: { regexp: regexpPlugin },
    rules: ${JSON.stringify(RULES)},
  },
];
`;
const root = createProject('nitpicker-regexp-characters-', {
  'policy.mjs': POLICY,
  'src/halved.ts': HALVED,
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

type Message = Pick<Linter.LintMessage, 'line' | 'message'> & {
  readonly ruleId?: string | null | undefined;
};

function found(messages: readonly Message[]) {
  return messages
    .map(({ ruleId, line, message }) => JSON.stringify([line, ruleId, message]))
    .toSorted();
}

function lint(code: string) {
  return new Linter().verify(code, CONFIG);
}

function reportsOf(
  code: string,
  report: Omit<Rule.ReportDescriptorOptions, 'loc'> & { message: string },
) {
  const rule: Rule.RuleModule = {
    meta: { fixable: 'code', hasSuggestions: true },
    create: (context) => ({
      Program() {
        context.report({ ...report, loc: { line: 1, column: 0 } });
      },
    }),
  };
  const plugins = { local: { rules: { probe: withWholeCharacters(rule) } } };
  return new Linter()
    .verify(code, { plugins, rules: { 'local/probe': 'error' } })
    .map(({ message, fix, suggestions }) => ({ message, fix, suggestions }));
}

describe('regular expression rules on characters outside the basic plane', () => {
  it('keeps the findings of a file whose patterns split such a character', async () => {
    const [result] = await lintProject({
      root,
      patterns: ['src/**/*.ts'],
      projectConfigName: undefined,
    });
    const messages = result?.messages ?? [];

    expect(new Set(messages.map(({ line }) => line))).toEqual(new Set([1, 2, 3]));
    expect(messages.every(({ message }) => message.isWellFormed())).toBe(true);
    expect(found(messages)).toEqual(found(lint(HALVED)));
  });

  it('offers fixes that rewrite whole characters', () => {
    const { output } = new Linter().verifyAndFix(
      String.raw`x = /😀{1,1}a/;
x = /\😀/;
`,
      CONFIG,
    );

    expect(output).toBe('x = /😀a/;\nx = /😀/;\n');
  });

  it('offers no fix that leaves half a character', () => {
    const quantified = lint('new RegExp("😀{1,1}");').filter(
      ({ ruleId }) => ruleId === 'regexp/no-useless-quantifier',
    );

    expect(quantified.map(({ fix }) => fix)).toEqual([undefined]);
  });

  it('joins the edits of one fix that together keep a character whole', () => {
    const [found] = reportsOf("x = '😀';", {
      message: 'half {{half}} of {{count}}',
      data: { half: '\uD83D', count: 2 },
      fix: (fixer) => [
        fixer.insertTextBeforeRange([0, 0], 'y = '),
        fixer.replaceTextRange([5, 6], '\uD83D'),
      ],
    });

    expect(found).toEqual({
      message: String.raw`half \ud83d of 2`,
      fix: { range: [0, 7], text: "y = x = '😀" },
      suggestions: undefined,
    });
  });

  it('keeps a suggestion that is whole and drops one that is not', () => {
    const [found] = reportsOf("x = '😀';", {
      message: 'plain',
      suggest: [
        { desc: 'whole', fix: (fixer) => fixer.replaceTextRange([5, 7], 'a') },
        { desc: 'half', fix: (fixer) => fixer.replaceTextRange([5, 7], '\uD83D') },
        { desc: 'none', fix: () => null },
      ],
    });

    expect(found?.suggestions).toEqual([{ desc: 'whole', fix: { range: [5, 7], text: 'a' } }]);
  });
});
