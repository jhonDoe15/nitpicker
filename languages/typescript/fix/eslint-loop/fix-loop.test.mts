import { Linter, type Rule } from 'eslint';
import { describe, expect, it } from 'vitest';
import { loopStep, newFixLoop } from './fix-loop.mts';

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

function looped(text: string, rules: readonly string[]) {
  const loop = newFixLoop();
  let current = text;
  let lints = 0;
  for (;;) {
    const messages = linter
      .verify(current, config(rules), 'file.js')
      .map(({ ruleId, line, fatal, fix }) => ({
        ruleId: ruleId ?? undefined,
        line,
        fatal: fatal,
        fix,
      }));
    lints += 1;
    const step = loopStep(loop, current, {
      messages,
      fatal: messages.some(({ fatal }) => fatal === true),
    });
    if (!step.again || step.output === undefined) {
      return {
        output: current,
        messages: step.messages.map(({ ruleId, line }) => ({ ruleId, line })),
        lints,
      };
    }
    current = step.output;
  }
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
