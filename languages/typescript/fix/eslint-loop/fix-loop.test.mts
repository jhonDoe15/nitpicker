import { Linter, type Rule } from 'eslint';
import { describe, expect, it } from 'vitest';
import { fixerFrom, type FixLoop, loopedFile, loopStep, newFixLoop } from './fix-loop.mts';

function replacing(from: RegExp, to: (found: string) => string): Rule.RuleModule {
  return {
    meta: { type: 'suggestion', fixable: 'code', schema: [] },
    create: (context) => ({
      Program: (node) => {
        const text = context.sourceCode.getText();
        const found = from.exec(text);
        if (found === null) {
          return;
        }
        const start = found.index;
        context.report({
          node,
          message: `replace ${found[0]}`,
          fix: (fixer) => fixer.replaceTextRange([start, start + found[0].length], to(found[0])),
        });
      },
    }),
  };
}

const plugin = {
  rules: {
    step: replacing(/a/u, () => 'b'),
    flip: replacing(/[xy]/u, (found) => (found === 'x' ? 'y' : 'x')),
    pair: replacing(/c/u, () => 'dd'),
  },
};

const linter = new Linter({ configType: 'flat' });

function config(rules: readonly string[]): Linter.Config[] {
  return [
    {
      files: ['**/*.js'],
      plugins: { test: plugin },
      rules: Object.fromEntries(rules.map((rule) => [`test/${rule}`, 'error'])),
    },
  ];
}

type Looped = {
  readonly output: string;
  readonly messages: readonly unknown[];
  readonly lints: number;
};

function lintOnce(text: string, rules: readonly string[]) {
  return linter
    .verify(text, config(rules), 'file.js')
    .map(({ ruleId, line, fatal, fix }) => ({ ruleId: ruleId ?? undefined, line, fatal, fix }));
}

function loopedFrom(text: string, rules: readonly string[], loop: FixLoop, lints: number): Looped {
  const messages = lintOnce(text, rules);
  const step = loopStep(loop, text, {
    messages,
    fatal: messages.some(({ fatal }) => fatal === true),
  });
  if (!step.again || step.output === undefined) {
    return {
      output: text,
      messages: step.messages.map(({ ruleId, line }) => ({ ruleId, line })),
      lints: lints + 1,
    };
  }
  return loopedFrom(step.output, rules, step.loop, lints + 1);
}

function looped(text: string, rules: readonly string[]): Looped {
  return loopedFrom(text, rules, newFixLoop(), 0);
}

function eslintLoop(text: string, rules: readonly string[]) {
  const result = linter.verifyAndFix(text, config(rules), 'file.js');
  return {
    output: result.output,
    messages: result.messages.map(({ ruleId, line }) => ({ ruleId: ruleId ?? undefined, line })),
  };
}

const cases: readonly (readonly [string, string, readonly string[]])[] = [
  ['nothing to fix', 'let q = 1;\n', ['step']],
  ['a few passes', 'let aaa = 1;\n', ['step']],
  ['more fixes than ESLint passes', `let ${'a'.repeat(14)} = 1;\n`, ['step']],
  ['a fix that undoes itself', 'let x = 1;\n', ['flip']],
  ['several rules together', 'let ac = 1;\nlet xa = 2;\n', ['step', 'flip', 'pair']],
  ['a parse error', 'let a = ;\n', ['step']],
  ['a parse error after a fix', 'let a = 1;\nlet c = 2\nc c;\n', ['pair']],
];

describe('loopStep', () => {
  it.each(cases)('ends like ESLint verifyAndFix with %s', (_name, text, rules) => {
    const { lints: _lints, ...ours } = looped(text, rules);
    expect(ours).toEqual(eslintLoop(text, rules));
  });
  it('lints once more after the last fix, like ESLint', () => {
    expect(looped('let aaa = 1;\n', ['step']).lints).toBe(4);
  });
  it('stops fixing after ESLint pass limit and reports what is left', () => {
    const result = looped(`let ${'a'.repeat(14)} = 1;\n`, ['step']);
    expect(result.lints).toBe(11);
    expect(result.messages).toEqual([{ ruleId: 'test/step', line: 1 }]);
  });
});

describe('fixerFrom', () => {
  it('refuses a fixer module without applyFixes', () => {
    expect(() => fixerFrom({ applyFixes: () => undefined })).toThrow(
      'ESLint no longer ships its source code fixer',
    );
    expect(() => fixerFrom(() => undefined)).toThrow(
      'ESLint no longer ships its source code fixer',
    );
  });
});

describe('loopedFile', () => {
  it('fixes a file from its text before the pass and hands on its loop', () => {
    const file = {
      name: 'a.js',
      output: undefined,
      fatal: false,
      messages: [{ ruleId: 'no-var', line: 1, fix: { range: [0, 3], text: 'let' } }],
    };

    const fixed = loopedFile(undefined, Buffer.from('var a = 1;\n'), file);
    const settled = loopedFile(fixed.step.loop, undefined, { ...file, messages: [] });

    expect([fixed.reported.output, fixed.step.again, fixed.step.loop.passes]).toEqual([
      'let a = 1;\n',
      true,
      1,
    ]);
    expect([settled.reported.output, settled.step.again, settled.step.loop.passes]).toEqual([
      undefined,
      false,
      1,
    ]);
  });
});
