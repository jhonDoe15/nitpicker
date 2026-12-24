import type { Linter } from 'eslint';
import { describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { configOfModule, variantOf, variantProject } from '../eslint-inventory.mts';
import { entryOf, eslintEntries } from '../eslint-entries.mts';
import { activeRules, metaOf } from './active-rules.mts';
import { variantInventoryOf } from './inventory-types.mts';

class FakeEslint {
  readonly config: Linter.Config;

  constructor({ overrideConfig }: { readonly overrideConfig: Linter.Config }) {
    this.config = overrideConfig;
  }

  calculateConfigForFile(): Promise<unknown> {
    return Promise.resolve(this.config);
  }
}

describe('the rules a config turns on', () => {
  it('reads severities and options in both forms', async () => {
    const rules: Linter.RulesRecord = {
      bare: 'error',
      off: 0,
      'no-restricted-syntax': [2, [{ message: 'Use y.' }], 'x'],
    };

    const active = await activeRules({ ESLint: FakeEslint, cwd: '.', files: ['a.ts'] }, [
      'eslint-lint',
      { rules },
    ]);

    expect(active.map(({ id, forms }) => [id, forms])).toEqual([
      ['bare', []],
      ['no-restricted-syntax', [{ message: 'Use y.' }]],
    ]);
  });
});

describe('the facts of an inventory', () => {
  it('keeps that a rule is deprecated', () => {
    expect(variantInventoryOf({ old: { deprecated: true } })).toEqual({
      old: { tools: [], forms: [], deprecated: true },
    });
  });

  it('names the presets that can fix a rule', () => {
    const entry = eslintEntries().find(({ rule }) => rule === 'prefer-const');

    expect(fieldOf(entry, 'fixableIn')).toEqual(['typescript', 'javascript']);
  });

  it('keeps the deprecation a rule declares', () => {
    expect(metaOf({ meta: { deprecated: true } })).toEqual({ deprecated: true });
  });

  it('says only that a rule reports it when the rule describes nothing', () => {
    const facts = { tools: ['eslint-lint'], forms: [] };

    expect(entryOf('unknown-rule', { typescript: facts }, []).summary).toBe(
      'Reported by the rule.',
    );
  });

  it('refuses a rule that no variant reports', () => {
    expect(() => entryOf('gone', {}, [])).toThrow(new Error('No variant reports the rule gone'));
  });
});

describe('an inventory that cannot be built', () => {
  it('refuses an unknown variant and a config without a default export', () => {
    expect(() => variantOf('cobol')).toThrow(new Error('Unknown ESLint inventory variant cobol'));
    expect(() => configOfModule({})).toThrow(
      new Error('The ESLint config module has no default export'),
    );
  });

  it('refuses a project file outside its folder', () => {
    expect(() => variantProject('typescript', { '../outside': '' })).toThrow(
      new Error('The project file ../outside is outside the project'),
    );
  });
});
