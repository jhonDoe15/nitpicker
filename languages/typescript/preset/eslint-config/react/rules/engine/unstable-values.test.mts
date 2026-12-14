import type { Rule } from 'eslint';
import { describe, expect, it } from 'vitest';
import { reactXRuleSource } from './unstable-values.mts';

const listeners: Rule.RuleListener = {};
const rule: Rule.RuleModule = { meta: { type: 'problem' }, create: () => listeners };

function isContext(value: object): value is Rule.RuleContext {
  return 'settings' in value && 'options' in value;
}

function contextOf(settings: Rule.RuleContext['settings']): Rule.RuleContext {
  const context = { settings, options: [] };
  if (!isContext(context)) {
    throw new Error('The context lost its shape.');
  }
  return context;
}

describe('the rule a react-x rule runs as', () => {
  it('is the ESLint rule itself when the engine does not answer that rule', () => {
    expect(reactXRuleSource('react-x/a-rule-the-engine-does-not-run', rule)).toBe(rule);
  });

  it('is a replay of the engine, with the same meta, when the engine answers that rule', () => {
    const replayed = reactXRuleSource('react-dom/no-script-url', rule);

    expect([replayed === rule, replayed.meta === rule.meta]).toEqual([false, true]);
  });

  it('runs the ESLint rule for a gated rule whose react-x settings hold more than a version', () => {
    const gated = reactXRuleSource('react-x/no-unstable-context-value', rule);

    expect(gated.create(contextOf({ 'react-x': { compilationMode: 'all' } }))).toBe(listeners);
  });
});
