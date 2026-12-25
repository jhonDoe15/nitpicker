import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { nitpickerRules } from '../index.mts';
import * as regexp from '../../eslint-config/regexp/regexp-engine.mts';
import * as accessibility from '../../eslint-config/react/rules/accessibility/accessibility-engine.mts';
import { domainTypeAwareFunctionalRules } from '../../eslint-config/strict/strict-domain.mts';
import * as i18n from '../../eslint-config/i18n/i18n-engine.mts';
import * as jest from '../../eslint-config/test-runner-engine/jest-engine.mts';
import * as vitest from '../../eslint-config/vitest/vitest-engine.mts';
import * as browserTests from '../../eslint-config/test-honesty/browser-tests/browser-test-engine.mts';
import {
  browserTestSettings,
  ENGINE_CORE_RULES,
  ENGINE_FIX_RULES,
  ENGINE_FORMATJS_RULES,
  ENGINE_FUNCTIONAL_RULES,
  ENGINE_JEST_RULES,
  ENGINE_JSX_A11Y_RULES,
  ENGINE_REACT_X_RULES,
  ENGINE_REGEXP_RULES,
  ENGINE_TESTING_LIBRARY_RULES,
  ENGINE_TYPESCRIPT_ESLINT_RULES,
  ENGINE_VITEST_RULES,
  conditionsHold,
  engineRuleName,
  engineSettings,
  fixesOnEngine,
  formatjsRulesOnEngine,
  formatjsSettings,
  isBrowserTestRuleOnEngine,
  isFunctionalRuleOnEngine,
  isJsxA11yRuleOnEngine,
  isReactXRuleOnEngine,
  isRegexpRuleOnEngine,
  isTestingLibraryRuleOnEngine,
  isTypedOnEngine,
  isTypescriptEslintRuleOnEngine,
  jestRulesOnEngine,
  jestSettings,
  regexpSettings,
  runsOnEngine,
  vitestRulesOnEngine,
  vitestSettings,
} from './engine-requests.mts';

describe('requests for plugin rules on the engine', () => {
  it('hands the oxlint run the Cypress and Playwright engine gate by name', () => {
    expect(isBrowserTestRuleOnEngine).toBe(browserTests.isBrowserTestRuleOnEngine);
    expect(browserTestSettings).toBe(browserTests.browserTestSettings);
    expect(isBrowserTestRuleOnEngine(['cypress/no-pause', 'error'])).toBe(true);
  });

  it('names only the plugin rules the engine runs', () => {
    expect(engineRuleName('nitpicker/no-silent-catch')).toBe('no-silent-catch');
    expect(engineRuleName('nitpicker/not-an-engine-rule')).toBe('nitpicker/not-an-engine-rule');
    expect(engineRuleName('no-silent-catch')).toBe('no-silent-catch');
  });

  it('knows the testing-library rules the engine has', () => {
    const source = readFileSync(
      new URL('../../../../../engine/src/typescript/rules/testing_library/mod.rs', import.meta.url),
      'utf8',
    );
    const listed = /pub const RULES: \[&str; \d+\] = \[([^\]]*)\]/u.exec(source)?.[1] ?? '';
    const engineRules = [...listed.matchAll(/"([^"]+)"/gu)].map(([, name]) => name ?? '');

    expect([...ENGINE_TESTING_LIBRARY_RULES]).toEqual(engineRules);
    expect(isTestingLibraryRuleOnEngine('testing-library/no-debugging-utils')).toBe(true);
    expect(isTestingLibraryRuleOnEngine('testing-library/no-container')).toBe(false);
  });

  it('knows the typescript-eslint rules the engine has', () => {
    const rules = '../../../../../engine/src/typescript/rules/typescript_eslint/';
    const listed = readFileSync(new URL(`${rules}mod.rs`, import.meta.url), 'utf8');
    const engineRules = [...listed.matchAll(/\((\w+)::RULE, \w+::check\)/gu)].map(
      ([, folder = '']) => {
        const source = readFileSync(new URL(`${rules}${folder}/mod.rs`, import.meta.url), 'utf8');
        return /^pub const RULE: &str = "([^"]+)";$/mu.exec(source)?.[1];
      },
    );

    expect([...ENGINE_TYPESCRIPT_ESLINT_RULES]).toEqual(engineRules);
    expect(isTypescriptEslintRuleOnEngine(['no-unused-private-class-members', 'error'])).toBe(
      false,
    );
  });

  it('knows the React rules the engine has, typed or not', () => {
    const rules = new URL('../../../../../engine/src/typescript/rules/', import.meta.url);
    const typedSource = readFileSync(new URL('typed/mod.rs', rules), 'utf8');
    const typedRules = [...typedSource.matchAll(/\(\s*"(react-x\/[^"]+)"/gu)].map(
      ([, name]) => name ?? '',
    );
    const plainSource = [
      'react_x/dom.rs',
      'react_x/index_key.rs',
      'react_x/keys.rs',
      'react_x/legacy/mod.rs',
      'react_x/legacy/nested.rs',
      'react_x/legacy/unstable.rs',
      'react_x/missing_key/mod.rs',
      'react_x/render/immutability/mod.rs',
      'react_x/render/purity.rs',
      'react_x/render/refs/mod.rs',
      'react_x/render/per_render/set_state.rs',
      'react_x/render/per_render/static_components.rs',
      'react_hooks/rules_of_hooks/mod.rs',
      'react_hooks/exhaustive_deps/mod.rs',
    ]
      .map((file) => readFileSync(new URL(file, rules), 'utf8'))
      .join('\n');
    const plainRules = [
      ...plainSource.matchAll(/: &str =\s+"(react-(?:x|dom|hooks)\/[^"]+)"/gu),
    ].map(([, name]) => name ?? '');

    const webApiSource = ['listeners.rs', 'timers.rs', 'observers.rs']
      .map((file) => readFileSync(new URL(`react_web_api/${file}`, rules), 'utf8'))
      .join('\n');
    const webApiRules = [...webApiSource.matchAll(/: &str =\s+"(react-web-api\/[^"]+)"/gu)].map(
      ([, name]) => name ?? '',
    );

    expect([...ENGINE_REACT_X_RULES].sort()).toEqual(
      [...typedRules, ...plainRules, ...webApiRules].sort(),
    );
    expect(isReactXRuleOnEngine('react-x/no-missing-key')).toBe(true);
    expect(isReactXRuleOnEngine('react-x/purity')).toBe(true);
    expect(isReactXRuleOnEngine('react-web-api/no-leaked-timeout')).toBe(true);
    expect(isReactXRuleOnEngine('react-web-api/no-leaked-fetch')).toBe(false);
    expect(isReactXRuleOnEngine('react-x/no-unstable-context-value')).toBe(true);
    expect(isReactXRuleOnEngine('react-x/no-unused-state')).toBe(false);
    expect(isTypedOnEngine('react-x/no-leaked-conditional-rendering')).toBe(true);
    expect(isTypedOnEngine('react-x/no-missing-key')).toBe(false);
  });

  it.each([...ENGINE_FIX_RULES])(
    'fixes %s on the engine, a rule whose module offers fixes',
    (ruleId) => {
      const meta = nitpickerRules.rules[ruleId.replace('nitpicker/', '')]?.meta;

      expect([
        runsOnEngine([ruleId, 'error']),
        meta?.fixable !== undefined || meta?.hasSuggestions === true,
      ]).toEqual([true, true]);
    },
  );

  it('keeps fixes in JavaScript for rules not listed', () => {
    expect([
      fixesOnEngine('nitpicker/no-comments'),
      fixesOnEngine('nitpicker/no-wasted-collection-step'),
      fixesOnEngine('nitpicker/no-mutating-method-in-domain'),
    ]).toEqual([true, false, false]);
  });

  it('knows which engine rules need types', () => {
    expect(isTypedOnEngine('nitpicker/no-mutating-method-in-domain')).toBe(true);
    expect(isTypedOnEngine('nitpicker/strict-boolean-expressions')).toBe(true);
    expect(isTypedOnEngine('nitpicker/no-silent-catch')).toBe(false);
    expect(isTypedOnEngine('eqeqeq')).toBe(false);
  });

  it('runs a rule on the engine unless it has options the engine has no facts for', () => {
    expect(runsOnEngine(['nitpicker/no-silent-catch', 'error'])).toBe(true);
    expect(runsOnEngine(['nitpicker/no-silent-catch', ['error', { allow: true }]])).toBe(false);
    expect(runsOnEngine(['nitpicker/no-production-console', ['error', {}]])).toBe(true);
    expect(runsOnEngine(['eqeqeq', 'error'])).toBe(false);
  });

  it('gives facts only for chosen engine rules', () => {
    const request = {
      rules: { 'nitpicker/no-production-console': 'error', eqeqeq: 'error' },
      filename: 'src/a.ts',
      project: { root: process.cwd(), environment: {} },
    };

    expect(engineSettings({ ...request, chosen: new Set(Object.keys(request.rules)) })).toEqual([
      'no-production-console.streams-allowed=false',
    ]);
    expect(engineSettings({ ...request, chosen: new Set() })).toEqual([]);
  });

  it('gives every file the facts of the project that chosen rules share', () => {
    const settings = engineSettings({
      rules: { 'nitpicker/no-production-console': 'error' },
      filename: 'src/a.test.ts',
      chosen: new Set(['nitpicker/no-production-console', 'nitpicker/no-io-in-loop']),
      project: { root: process.cwd(), environment: {} },
    });

    expect(settings).toEqual([
      'no-production-console.streams-allowed=false',
      expect.stringMatching(/^no-io-in-loop\.test-sources=.+test-sources\.tsv$/u),
    ]);
  });

  it('checks the conditions the engine asked about', () => {
    const rule = 'nitpicker/report-module-load-effects';

    expect(conditionsHold(rule, undefined, 'a.ts')).toBe(true);
    expect(conditionsHold(rule, [['not-stylesheet', './a']], 'a.ts')).toBe(true);
    expect(conditionsHold(rule, [['not-stylesheet', './a.css']], 'a.ts')).toBe(false);
    expect(() => conditionsHold(rule, [['unknown', 'x']], 'a.ts')).toThrow(
      'The engine asked nitpicker/report-module-load-effects about unknown',
    );
    expect(() => conditionsHold('eqeqeq', [['not-stylesheet', 'x']], 'a.ts')).toThrow('eqeqeq');
  });

  it('knows the ESLint core rules the engine has', () => {
    const source = readFileSync(
      new URL('../../../../../engine/src/typescript/rules/eslint_core/mod.rs', import.meta.url),
      'utf8',
    );
    const engineRules = [...source.matchAll(/\(\s*"eslint\/([^"]+)"/gu)].map(
      ([, name]) => name ?? '',
    );

    expect([...ENGINE_CORE_RULES]).toEqual(engineRules);
  });

  it('runs core rules on the engine with their options, named by ESLint id with a prefix', () => {
    const options = [{ selector: 'WithStatement', message: 'No with.' }];
    const rules = { 'no-restricted-syntax': ['error', ...options], 'no-octal': 'error', eqeqeq: 2 };
    const request = {
      rules,
      filename: 'src/a.ts',
      project: { root: process.cwd(), environment: {} },
    };

    expect(engineRuleName('no-octal')).toBe('eslint/no-octal');
    expect(engineRuleName('nitpicker/no-octal')).toBe('nitpicker/no-octal');
    expect(runsOnEngine(['no-restricted-syntax', ['error', ...options]])).toBe(true);
    expect(
      engineSettings({ ...request, chosen: new Set(['no-restricted-syntax', 'no-octal']) }),
    ).toEqual([
      `eslint/no-restricted-syntax.options=${JSON.stringify(options)}`,
      'eslint/no-octal.options=[]',
    ]);
    expect(engineSettings({ ...request, chosen: new Set(['no-octal']) })).toEqual([
      'eslint/no-octal.options=[]',
    ]);
    expect(engineSettings({ ...request, rules: {}, chosen: new Set(['no-octal']) })).toEqual([]);
  });

  it('knows the functional rules the engine has, each one under its plugin id', () => {
    const source = readFileSync(
      new URL('../../../../../engine/src/typescript/rules/functional/mod.rs', import.meta.url),
      'utf8',
    );
    const named = new Map(
      [...source.matchAll(/^const (\w+): &str = "([^"]+)";$/gmu)].map(([, key, id]) => [key, id]),
    );
    const listed = /pub const RULES: [^=]+= \[([^\]]*)\]/u.exec(source)?.[1] ?? '';
    const engineRules = [...listed.matchAll(/\((\w+), check\)/gu)].map(
      ([, key]) => named.get(key ?? '') ?? '',
    );

    expect([...ENGINE_FUNCTIONAL_RULES]).toEqual(engineRules);
    expect(engineRuleName('functional/no-let')).toBe('functional/no-let');
    expect(isTypedOnEngine('functional/no-let')).toBe(false);
  });

  it('runs a functional rule on the engine only with its default options', () => {
    expect(isFunctionalRuleOnEngine(['functional/no-let', 'error'])).toBe(true);
    expect(isFunctionalRuleOnEngine(['functional/no-let', ['error']])).toBe(true);
    expect(
      isFunctionalRuleOnEngine(['functional/no-let', ['error', { allowInFunctions: true }]]),
    ).toBe(false);
    expect(isFunctionalRuleOnEngine(['no-let', 'error'])).toBe(false);
  });

  it('runs prefer-immutable-types on the engine, with types, only with the options of the domain preset', () => {
    const ported = { enforcement: 'ReadonlyDeep', variables: { ignoreInFunctions: true } };
    const typed = readFileSync(
      new URL('../../../../../engine/src/typescript/rules/typed/mod.rs', import.meta.url),
      'utf8',
    );

    expect(
      typed.match(/\(super::functional::immutable::RULE, super::functional::immutable::check\)/gu),
    ).toHaveLength(1);
    expect(isFunctionalRuleOnEngine(['functional/prefer-immutable-types', ['error', ported]])).toBe(
      true,
    );
    expect(
      isFunctionalRuleOnEngine([
        'functional/prefer-immutable-types',
        domainTypeAwareFunctionalRules['functional/prefer-immutable-types'],
      ]),
    ).toBe(true);
    expect(isFunctionalRuleOnEngine(['functional/prefer-immutable-types', 'error'])).toBe(false);
    expect(
      isFunctionalRuleOnEngine([
        'functional/prefer-immutable-types',
        ['error', { ...ported, enforcement: 'Immutable' }],
      ]),
    ).toBe(false);
    expect(isTypedOnEngine('functional/prefer-immutable-types')).toBe(true);
    expect(engineRuleName('functional/prefer-immutable-types')).toBe(
      'functional/prefer-immutable-types',
    );
  });

  it('hands the lint bridge the regexp rule requests of the regexp config', () => {
    expect(ENGINE_REGEXP_RULES).toBe(regexp.ENGINE_REGEXP_RULES);
    expect(isRegexpRuleOnEngine).toBe(regexp.isRegexpRuleOnEngine);
    expect(regexpSettings).toBe(regexp.regexpSettings);
  });

  it('hands the lint bridge the jsx-a11y rule requests of the React config', () => {
    expect(ENGINE_JSX_A11Y_RULES).toBe(accessibility.ENGINE_JSX_A11Y_RULES);
    expect(isJsxA11yRuleOnEngine).toBe(accessibility.isJsxA11yRuleOnEngine);
  });

  it('hands the lint bridge the vitest rule requests of the vitest config', () => {
    expect(ENGINE_VITEST_RULES).toBe(vitest.ENGINE_VITEST_RULES);
    expect(vitestRulesOnEngine).toBe(vitest.vitestRulesOnEngine);
    expect(vitestSettings).toBe(vitest.vitestSettings);
  });

  it('hands the lint bridge the jest rule requests of the runner config', () => {
    expect(ENGINE_JEST_RULES).toBe(jest.ENGINE_JEST_RULES);
    expect(jestRulesOnEngine).toBe(jest.jestRulesOnEngine);
    expect(jestSettings).toBe(jest.jestSettings);
  });

  it('hands the lint bridge the formatjs rule requests of the i18n config', () => {
    expect(ENGINE_FORMATJS_RULES).toBe(i18n.ENGINE_FORMATJS_RULES);
    expect(formatjsRulesOnEngine).toBe(i18n.formatjsRulesOnEngine);
    expect(formatjsSettings).toBe(i18n.formatjsSettings);
  });
});
