import { readFileSync } from 'node:fs';
import { ESLint, type Linter } from 'eslint';
import { describe, expect, it } from 'vitest';
import { fieldOf, fieldsOf } from '../../../../../../../shared/values/readers.mts';
import { accessibilityRuleOptions, reactPlugins } from '../../react-plugins.mts';
import { ENGINE_JSX_A11Y_RULES, isJsxA11yRuleOnEngine } from './accessibility-engine.mts';

function engineRules(): string[] {
  const source = readFileSync(
    new URL('../../../../../../../engine/src/typescript/rules/jsx_a11y/mod.rs', import.meta.url),
    'utf8',
  );
  const listed = /pub const RULES: \[&str; \d+\] = \[([^\]]*)\]/u.exec(source)?.[1] ?? '';
  return [...listed.matchAll(/"([^"]+)"/gu)].map(([, name]) => name ?? '');
}

describe('the jsx-a11y rules on the engine', () => {
  it('lists the rules the engine has, which are every accessibility rule of the preset', () => {
    expect([...ENGINE_JSX_A11Y_RULES.keys()]).toEqual(engineRules());
    expect([...ENGINE_JSX_A11Y_RULES.keys()].sort()).toEqual(
      Object.keys(accessibilityRuleOptions).sort(),
    );
  });

  it('runs each rule with the options the preset gives it, as written and as ESLint resolves them', async () => {
    const rules: Linter.RulesRecord = Object.fromEntries(
      Object.entries(accessibilityRuleOptions).map(
        ([ruleId, setting]): [string, Linter.RuleEntry] => [ruleId, ['error', ...setting.slice(1)]],
      ),
    );
    const plugins = { 'jsx-a11y': { rules: reactPlugins['jsx-a11y']?.rules ?? {} } };
    const eslint = new ESLint({ overrideConfigFile: true, overrideConfig: [{ plugins, rules }] });
    const config: unknown = await eslint.calculateConfigForFile('page.js');
    const resolved = fieldsOf(fieldOf(config, 'rules'));
    const entries = Object.entries(accessibilityRuleOptions);
    const forms = entries.map(([ruleId, setting]) =>
      [setting, resolved[ruleId]].map((form) => isJsxA11yRuleOnEngine([ruleId, form], {})),
    );
    expect(forms).toEqual(entries.map(() => [true, true]));
  });

  it('leaves a rule given other options, or any jsx-a11y-x setting, to the plugin', () => {
    expect(isJsxA11yRuleOnEngine(['jsx-a11y/alt-text', 'error'], undefined)).toBe(true);
    expect(isJsxA11yRuleOnEngine(['jsx-a11y/alt-text', ['warn']], {})).toBe(true);
    expect(isJsxA11yRuleOnEngine(['jsx-a11y/alt-text', ['error', { elements: ['img'] }]], {})).toBe(
      false,
    );
    expect(isJsxA11yRuleOnEngine(['jsx-a11y/label-has-associated-control', 'error'], {})).toBe(
      false,
    );
    expect(
      isJsxA11yRuleOnEngine(['jsx-a11y/alt-text', 'error'], { 'jsx-a11y-x': { components: {} } }),
    ).toBe(false);
    expect(isJsxA11yRuleOnEngine(['jsx-a11y/lang', 'error'], {})).toBe(false);
    expect(isJsxA11yRuleOnEngine(['jsx-a11y/alt-text', ['error', {}, {}]], {})).toBe(false);
    expect(isJsxA11yRuleOnEngine(['jsx-a11y/alt-text', ['error', 'img']], {})).toBe(false);
  });
});
