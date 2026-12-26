import type { Rule } from 'eslint';
import { policyPlugin } from '../../registry/policy-plugins.mts';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { replayDecorationOf } from '../../../eslint-plugin/replay/decorations/replay-decoration.mts';
import { ruleNamed } from '../../typed/rule-views.mts';
import { hooksRule } from './hooks-engine.mts';

const hooks = policyPlugin('eslint-plugin-react-hooks');

const ENGINE_RULE = 'exhaustive-deps';
const upstream = ruleNamed(hooks.rules, ENGINE_RULE);

function isContext(value: object): value is Rule.RuleContext {
  return 'settings' in value && 'options' in value && 'cwd' in value && 'filename' in value;
}

function contextOf(options: readonly unknown[], settings: Rule.RuleContext['settings']) {
  const context = { options, settings, cwd: '/project', filename: '/project/a.ts' };
  if (!isContext(context)) {
    throw new Error('The context lost its shape.');
  }
  return context;
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe('a react-hooks rule', () => {
  it('is the upstream rule itself when the engine does not run it', () => {
    expect(hooksRule('use-memo')).toBe(ruleNamed(hooks.rules, 'use-memo'));
  });

  it.each([
    ['no options and no settings', [], {}, true],
    ['an options list', [{ additionalHooks: 'useX' }], {}, false],
    [
      'effect hooks given as a string',
      [],
      { 'react-hooks': { additionalEffectHooks: 'a' } },
      false,
    ],
    ['effect hooks given as a list', [], { 'react-hooks': { additionalEffectHooks: [] } }, true],
  ])('is replayed by the engine for %s: %s', (_name, options, settings, replayed) => {
    const decoration = replayDecorationOf(hooksRule(ENGINE_RULE), { options, settings });

    expect(decoration !== undefined).toBe(replayed);
  });

  it.each([
    ['it has options', [{ additionalHooks: 'useX' }]],
    ['it has none, and the engine has no answer for the file', []],
  ])('runs the upstream rule when %s', (_name, options) => {
    const listeners: Rule.RuleListener = {};
    const create = vi.spyOn(upstream, 'create').mockReturnValue(listeners);
    const context = contextOf(options, {});

    expect(hooksRule(ENGINE_RULE).create(context)).toBe(listeners);
    expect(create).toHaveBeenCalledWith(context);
  });
});
