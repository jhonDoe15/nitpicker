import { AST_TOKEN_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { pluginRule, reportedNode, ruleModule } from './report-filter.mts';

const POSITION = { line: 1, column: 0 };
const LOCATION = { start: POSITION, end: POSITION };
const BASE_RULE = { meta: { messages: {} }, create: () => ({}) };
const NOT_LOADED = 'The rule sample could not be loaded.';

describe('reportedNode', () => {
  it('finds nothing in a report that names only a location', () => {
    expect(reportedNode({ messageId: 'found', loc: LOCATION })).toBeUndefined();
  });

  it('finds nothing in a report on a token', () => {
    const token: TSESTree.Comment = {
      type: AST_TOKEN_TYPES.Line,
      value: '',
      range: [0, 2],
      loc: LOCATION,
    };

    expect(reportedNode({ messageId: 'found', node: token })).toBeUndefined();
  });
});

describe('the rule taken from a loaded module', () => {
  it.each([undefined, {}, { create: 1, meta: {} }])('refuses %o', (value) => {
    expect(() => ruleModule(value, 'sample')).toThrow(NOT_LOADED);
  });

  it('is found by name in a plugin', () => {
    expect(pluginRule({ rules: { sample: BASE_RULE } }, 'sample')).toBe(BASE_RULE);
  });

  it.each([{}, { rules: 1 }, { rules: {} }])('is missing from the plugin %o', (plugin) => {
    expect(() => pluginRule(plugin, 'sample')).toThrow(NOT_LOADED);
  });
});
