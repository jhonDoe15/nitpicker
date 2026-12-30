import { ESLint, type Linter } from 'eslint';
import { describe, expect, it } from 'vitest';
import { withRulesMerged } from './merged-rules.mts';

const FILES = ['**/*.ts'];

function calculated(overrideConfig: Linter.Config[]): Promise<unknown> {
  const eslint = new ESLint({ cwd: '/project', overrideConfigFile: true, overrideConfig });
  return eslint.calculateConfigForFile('src/a.ts');
}

describe('the rules of several entries merged at once', () => {
  it('are the ones ESLint merges entry by entry', async () => {
    const entries: Linter.Config[] = [
      { files: FILES, rules: { eqeqeq: ['error', 'smart'], 'no-var': 'error', curly: 2 } },
      { ignores: ['dist/**'], rules: { eqeqeq: 'warn', 'max-lines': ['error', { max: 300 }] } },
      { files: FILES, languageOptions: { globals: { process: 'readonly' } } },
      { files: FILES, rules: { eqeqeq: ['off'], 'max-lines': ['warn', { max: 500 }], curly: 0 } },
      { rules: { curly: ['error', 'multi'], 'no-eval': 'error' } },
    ];

    expect(await calculated(withRulesMerged(entries))).toEqual(await calculated(entries));
  });

  it('leaves a setting ESLint rejects to ESLint, also when a later entry replaces it', () => {
    const rejected: Linter.RulesRecord = {};
    Reflect.set(rejected, 'no-var', 'loud');
    const entries: Linter.Config[] = [
      { files: FILES, rules: rejected },
      { files: FILES, rules: { 'no-var': 'error' } },
    ];

    expect(withRulesMerged(entries)).toEqual(entries);
  });
});
