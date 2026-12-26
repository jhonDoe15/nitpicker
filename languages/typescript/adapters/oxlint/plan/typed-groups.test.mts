import { describe, expect, it } from 'vitest';
import {
  diagnosticsOf,
  lintResultsOf,
  planOf,
  type OxlintPlan,
  type PlanGroup,
} from './oxlint-shapes.mts';
import { residualRulesOf, typedGroups } from './typed-groups.mts';

const group = (rules: readonly string[], programRules?: readonly string[]): PlanGroup => ({
  files: ['src/a.ts'],
  rules: Object.fromEntries(rules.map((ruleId) => [ruleId, 'error'])),
  ...(programRules === undefined ? {} : { programRules }),
});

const plan = (groups: readonly PlanGroup[]): OxlintPlan => ({
  groups,
  noInlineConfig: [],
  typedPluginRules: [
    '@typescript-eslint/no-floating-promises',
    '@typescript-eslint/naming-convention',
    'nitpicker/no-parameter-mutation',
    'nitpicker/no-falsy-default',
    'react-x/no-unused-props',
  ],
  ruleMessages: {},
  nativeRules: [{ scope: 'typescript', value: 'no-floating-promises', type_aware: true }],
});

const ported = new Set(['nitpicker/no-parameter-mutation', 'nitpicker/no-falsy-default']);

describe('typed rules left for the residual ESLint pass', () => {
  it('leaves out typed rules that oxlint runs natively', () => {
    const native = group([
      '@typescript-eslint/no-floating-promises',
      'nitpicker/no-parameter-mutation',
      'no-debugger',
    ]);

    expect(residualRulesOf(plan([native]))(native)).toEqual(['nitpicker/no-parameter-mutation']);
  });

  it('keeps typed rules that run as bridged plugin rules and the program rules', () => {
    const bridged = group(
      ['@typescript-eslint/naming-convention', 'nitpicker/no-falsy-default'],
      ['nitpicker/no-parameter-mutation'],
    );

    expect(residualRulesOf(plan([bridged]))(bridged)).toEqual([
      '@typescript-eslint/naming-convention',
      'nitpicker/no-falsy-default',
      'nitpicker/no-parameter-mutation',
    ]);
  });
});

describe('plan groups whose typed rules go to the engine', () => {
  const engine = new Set([...ported, '@typescript-eslint/naming-convention']);
  const own = group(['nitpicker/no-parameter-mutation', 'react-x/no-unused-props']);
  const whole = group(['@typescript-eslint/naming-convention', 'no-debugger']);
  const partial = group(['@typescript-eslint/naming-convention', 'react-x/no-unused-props']);
  const untyped = group(['@typescript-eslint/no-floating-promises', 'no-debugger']);

  it('takes every group with a rule of our own, which nothing else can run', () => {
    expect(typedGroups(plan([own, untyped]), engine)).toEqual([own]);
  });

  it("takes a group with other plugins' rules only when the engine runs all of its typed ones", () => {
    expect(typedGroups(plan([whole, partial]), engine)).toEqual([whole]);
  });
});

describe('the shapes of what the engines report', () => {
  it('refuses a report that is not a lint plan', () => {
    expect(() => planOf({ groups: [] })).toThrow('oxlint planning did not report a lint plan');
  });

  it('refuses a report without diagnostics', () => {
    expect(() => diagnosticsOf({ diagnostics: [{ filename: 'a.ts' }] })).toThrow(
      'oxlint did not report its diagnostics',
    );
    expect(diagnosticsOf({ diagnostics: [{ filename: 'a.ts', message: 'm' }] })).toEqual([
      { filename: 'a.ts', message: 'm' },
    ]);
  });

  it('refuses lint results that lack a file path or messages', () => {
    expect(() => lintResultsOf([{ filePath: 'a.ts' }])).toThrow(
      'ESLint did not report lint results',
    );
    expect(lintResultsOf([{ filePath: 'a.ts', messages: [] }])).toEqual([
      { filePath: 'a.ts', messages: [] },
    ]);
  });
});
