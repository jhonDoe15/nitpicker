import type { Rule } from 'eslint';
import { Linter } from 'eslint';
import hooks from 'eslint-plugin-react-hooks';
import parser from '@typescript-eslint/parser';
import { describe, expect, it } from 'vitest';
import { ruleNamed } from '../../../../typed/rule-views.mts';
import { withReportFilter } from '../../../../rule-hints.mts';
import { withHookExemptions } from './hook-exemptions.mts';
import { exemptHookCases, keptHookCases } from './test-support/hook-cases.mts';

const upstream = ruleNamed(hooks.rules, 'rules-of-hooks');

const byLocation = withReportFilter(upstream, () => (descriptor) => {
  const loc = 'node' in descriptor ? descriptor.node.loc : descriptor.loc;
  return loc === null || loc === undefined || !('message' in descriptor)
    ? undefined
    : { loc, message: descriptor.message };
});

function unfiltered(rule: Rule.RuleModule, code: string, filename: string): string[] {
  const linter = new Linter();
  return linter
    .verify(
      code,
      [
        {
          files: ['**/*.ts', '**/*.tsx'],
          languageOptions: { parser },
          plugins: { hooks: { rules: { 'rules-of-hooks': rule } } },
          rules: { 'hooks/rules-of-hooks': 'error' },
        },
      ],
      filename,
    )
    .map(({ message }) => message);
}

function findings(rule: Rule.RuleModule, code: string, filename: string): string[] {
  return unfiltered(withHookExemptions(rule), code, filename);
}

const HOOK_REPORT = 'React Hook';
const SOURCE = 'src/button.tsx';
const exempt = exemptHookCases;
const kept = keptHookCases;

describe('react-hooks/rules-of-hooks exemptions', () => {
  it.each(exempt)('drops %s', (_name, filename, code) => {
    expect(findings(upstream, code, filename)).toStrictEqual([]);
    expect(findings(byLocation, code, filename)).toStrictEqual([]);
  });

  it.each(kept)('keeps %s', (_name, filename, code) => {
    const reported = unfiltered(upstream, code, filename);
    const starts = new Set(reported.map((message) => message.slice(0, HOOK_REPORT.length)));
    expect(starts).toStrictEqual(new Set([HOOK_REPORT]));
    expect(findings(upstream, code, filename)).toStrictEqual(reported);
    expect(findings(byLocation, code, filename)).toStrictEqual(reported);
  });

  it('keeps a replayed report whose position lies outside the file', () => {
    const outside: Rule.RuleModule = {
      ...upstream,
      create: (context) => ({
        Program: () => {
          context.report({
            loc: { line: 99, column: 0 },
            message:
              'React Hook "useX" is called conditionally. React Hooks must be called ' +
              'in the exact same order in every component render.',
          });
        },
      }),
    };
    expect(findings(outside, 'export {};', SOURCE)).toHaveLength(1);
  });

  it('keeps a report that names a message id instead of a message', () => {
    const named: Rule.RuleModule = {
      meta: { messages: { conditional: 'React Hook is called conditionally.' } },
      create: (context) => ({
        Program: (node) => {
          context.report({ node, messageId: 'conditional' });
        },
      }),
    };
    expect(findings(named, 'export {};', SOURCE)).toEqual(['React Hook is called conditionally.']);
  });

  it.each(exempt)('reports %s without the filter', (_name, filename, code) => {
    const afterFilter = findings(upstream, code, filename);
    expect(unfiltered(upstream, code, filename)).not.toStrictEqual(afterFilter);
  });
});
