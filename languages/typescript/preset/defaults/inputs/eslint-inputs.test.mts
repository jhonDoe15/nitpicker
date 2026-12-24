import { describe, expect, it } from 'vitest';
import { applyRuleExceptions, entriesOf, pluginOf } from '../eslint-inputs.mts';

describe('the checks on the untyped ESLint inputs', () => {
  it('passes entries and plugins through', () => {
    const entries = [{ rules: {} }];
    const plugin = { rules: {} };

    expect(entriesOf(entries)).toBe(entries);
    expect(pluginOf(plugin)).toBe(plugin);
  });

  it('refuses entries that are not an array', () => {
    expect(() => entriesOf({})).toThrow(new TypeError('ESLint policy entries must be an array'));
  });

  it.each([undefined, 'plugin', {}])('refuses %j as a plugin', (value) => {
    expect(() => pluginOf(value)).toThrow(
      new TypeError('The nitpicker ESLint plugin does not load'),
    );
  });
});

describe('applyRuleExceptions', () => {
  const entries: Parameters<typeof applyRuleExceptions>[0] = [{ rules: { 'no-console': 'error' } }];

  it.each([true, false])(
    'keeps the entries without exceptions, project rules %s',
    (projectRules) => {
      expect(applyRuleExceptions(entries, [], { projectRules })).toEqual(entries);
    },
  );
});
