import { Linter } from 'eslint';
import { describe, expect, it } from 'vitest';
import { fieldOf, listOf, textOf } from '../../../shared/values/readers.mts';
import { strictPresetConfig as untypedStrictPresetConfig } from '../../typescript/preset/eslint-config/strict.mts';
import { defaultResolvedLayout } from '../../typescript/preset/layout.mts';
import {
  JAVASCRIPT_ONLY_RULES,
  JSDOC_RULE_OPTIONS,
  applyJavascriptDialect,
  scriptRuleEntries,
} from './eslint-dialect.mts';

type ConfigEntry = Linter.Config;

const strictPresetConfig: (layout: typeof defaultResolvedLayout, options: object) => ConfigEntry[] =
  untypedStrictPresetConfig;

function isLinterConfig(value: unknown): value is Linter.Config {
  return typeof value === 'object' && value !== null;
}

const javascript = { preset: 'javascript' };
const REWRITTEN_SELECTOR =
  "AssignmentExpression[left.type='MemberExpression']:not([left.object.name='exports']):not([left.object.name='module'][left.property.name='exports']):not([left.object.object.name='module'][left.object.property.name='exports'])";
const JAVASCRIPT_FILES = '**/*.{js,mjs,cjs,jsx}';
const TYPESCRIPT_FILES = '**/*.{ts,mts,cts}';

function ruleSettings(entries: ConfigEntry[], rule: string): unknown[] {
  return entries.flatMap((entry) =>
    entry.rules !== undefined && rule in entry.rules ? [entry.rules[rule]] : [],
  );
}

function entriesFor(entries: ConfigEntry[], glob: string): ConfigEntry[] {
  return entries.filter((entry) =>
    entry.files?.every((pattern: unknown) => [pattern].flat().includes(glob)),
  );
}

function selectors(setting: unknown): unknown[] {
  return listOf(setting)
    .slice(1)
    .map((restriction) => fieldOf(restriction, 'selector') ?? restriction);
}

describe('applyJavascriptDialect', () => {
  const strict = strictPresetConfig(defaultResolvedLayout, {});

  it('returns the entries untouched for the TypeScript preset', () => {
    expect(applyJavascriptDialect(strict, {})).toBe(strict);
    expect(applyJavascriptDialect(strict, { preset: 'java' })).toBe(strict);
    expect(applyJavascriptDialect(strict, undefined)).toBe(strict);
  });

  it('splits an entry the dialect changes: TypeScript files keep the TypeScript rules', () => {
    const entry: ConfigEntry = {
      files: ['src/**'],
      rules: {
        '@typescript-eslint/consistent-type-definitions': ['error', 'type'],
        '@typescript-eslint/consistent-type-imports': 'error',
        '@typescript-eslint/no-require-imports': 'error',
        'no-undef': 'error',
      },
    };
    expect(applyJavascriptDialect([entry], javascript)).toEqual([
      { ...entry, files: [['src/**', TYPESCRIPT_FILES]] },
      { files: [['src/**', JAVASCRIPT_FILES]], rules: { 'no-undef': 'error' } },
    ]);
  });

  it('restricts an entry without files to the files of each dialect', () => {
    const [typescript, javascriptEntry] = applyJavascriptDialect(
      [{ rules: { '@typescript-eslint/no-require-imports': 'error' } }],
      javascript,
    );
    expect(typescript?.files).toEqual([TYPESCRIPT_FILES]);
    expect(javascriptEntry).toEqual({ files: [JAVASCRIPT_FILES], rules: {} });
  });

  it('keeps entries the dialect does not change as they are', () => {
    const ignores: ConfigEntry = { ignores: ['dist/**'] };
    const unchanged: ConfigEntry = { files: ['src/**'], rules: { 'no-undef': 'error' } };
    const result = applyJavascriptDialect([ignores, unchanged], javascript);
    expect(result[0]).toBe(ignores);
    expect(result[1]).toBe(unchanged);
    expect(result).toHaveLength(2);
  });

  it('maps the comment, unknown, guard and module-load rules to JSDoc for JavaScript files only', () => {
    const moduleEffects: ConfigEntry = {
      rules: { 'nitpicker/report-module-load-effects': 'error' },
    };
    const mapped = applyJavascriptDialect([...strict, moduleEffects], javascript);
    const settings = Object.entries(JSDOC_RULE_OPTIONS).map(([rule, options]) => ({
      rule,
      options,
      forJavascript: ruleSettings(entriesFor(mapped, JAVASCRIPT_FILES), rule),
      forTypescript: ruleSettings(entriesFor(mapped, TYPESCRIPT_FILES), rule),
    }));
    expect(settings.map(({ rule, forJavascript }) => [rule, forJavascript.length > 0])).toEqual(
      settings.map(({ rule }) => [rule, true]),
    );
    expect(
      settings.map(({ rule, forJavascript, forTypescript }) => [
        rule,
        forJavascript.length === forTypescript.length,
      ]),
    ).toEqual(settings.map(({ rule }) => [rule, true]));
    expect(settings.map(({ rule, forJavascript }) => [rule, forJavascript])).toEqual(
      settings.map(({ rule, options, forJavascript }) => [
        rule,
        forJavascript.map(() => ['error', options]),
      ]),
    );
    expect(settings.map(({ rule, forTypescript }) => [rule, forTypescript])).toEqual(
      settings.map(({ rule, forTypescript }) => [rule, forTypescript.map(() => 'error')]),
    );
  });

  it('does not turn a disabled mapped rule on', () => {
    const entries: ConfigEntry[] = [
      {
        rules: {
          'nitpicker/no-comments': 'off',
          'nitpicker/no-unknown-in-domain': 0,
          'nitpicker/no-handwritten-boundary-guard': ['off'],
        },
      },
    ];
    expect(applyJavascriptDialect(entries, javascript)).toEqual(entries);
  });

  it('maps a rule written as a numeric severity', () => {
    const [, mapped] = applyJavascriptDialect(
      [{ rules: { 'nitpicker/no-comments': 2, 'nitpicker/no-unknown-in-domain': 'warn' } }],
      javascript,
    );
    expect(mapped?.rules).toEqual({
      'nitpicker/no-comments': [2, { jsdocTypes: true }],
      'nitpicker/no-unknown-in-domain': ['warn', { jsdoc: true }],
    });
  });

  it('removes the syntax selectors that only match TypeScript nodes from JavaScript files', () => {
    const mapped = applyJavascriptDialect(strict, javascript);
    const before = ruleSettings(strict, 'no-restricted-syntax');
    const forJavascript = ruleSettings(
      entriesFor(mapped, JAVASCRIPT_FILES),
      'no-restricted-syntax',
    );
    const forTypescript = ruleSettings(
      entriesFor(mapped, TYPESCRIPT_FILES),
      'no-restricted-syntax',
    );
    expect(forTypescript).toEqual(before);
    const typescriptOnly = (text: unknown) => /\bTS[A-Z]/.test(textOf(text));
    expect(forTypescript.flatMap(selectors).some(typescriptOnly)).toBe(true);
    expect(forJavascript.flatMap(selectors).some(typescriptOnly)).toBe(false);
    expect(forJavascript.map((setting) => selectors(setting).length)).toEqual(
      forTypescript.map(
        (setting) => selectors(setting).filter((text: unknown) => !typescriptOnly(text)).length,
      ),
    );
  });

  it('removes the TypeScript-only null selector from the null rule in JavaScript files', () => {
    const mapped = applyJavascriptDialect(strict, javascript);
    const [forJavascript] = ruleSettings(entriesFor(mapped, JAVASCRIPT_FILES), 'nitpicker/no-null');
    const [forTypescript] = ruleSettings(entriesFor(mapped, TYPESCRIPT_FILES), 'nitpicker/no-null');

    expect(selectors(forTypescript)).toHaveLength(2);
    expect(selectors(forJavascript)).toEqual([selectors(forTypescript)[0]]);
  });

  it('keeps severity and string selectors when filtering restrictions', () => {
    const entries: ConfigEntry[] = [
      {
        rules: {
          'no-restricted-syntax': [
            'warn',
            'TSAnyKeyword',
            'ForStatement',
            { selector: 'TSEnumDeclaration', message: 'enum' },
            { selector: 'WhileStatement', message: 'while' },
          ],
        },
      },
    ];
    const [, forJavascript] = applyJavascriptDialect(entries, javascript);
    expect(forJavascript?.rules?.['no-restricted-syntax']).toEqual([
      'warn',
      'ForStatement',
      { selector: 'WhileStatement', message: 'while' },
    ]);
  });

  it('rewrites a restriction written as a selector string', () => {
    const selector = "AssignmentExpression[left.type='MemberExpression']";
    const entries: ConfigEntry[] = [{ rules: { 'no-restricted-syntax': ['error', selector] } }];
    const [, forJavascript] = applyJavascriptDialect(entries, javascript);
    const [rewritten] = listOf(forJavascript?.rules?.['no-restricted-syntax']).slice(1);
    expect(rewritten).toBe(REWRITTEN_SELECTOR);
  });

  it('rewrites a restriction object in place, keeping its message', () => {
    const selector = "AssignmentExpression[left.type='MemberExpression']";
    const entries: ConfigEntry[] = [
      { rules: { 'no-restricted-syntax': ['error', { selector, message: 'no mutation' }] } },
    ];
    const [, forJavascript] = applyJavascriptDialect(entries, javascript);
    const [rewritten] = listOf(forJavascript?.rules?.['no-restricted-syntax']).slice(1);
    expect(fieldOf(rewritten, 'message')).toBe('no mutation');
    expect(fieldOf(rewritten, 'selector')).toBe(REWRITTEN_SELECTOR);
  });

  it('does not filter a no-restricted-syntax rule that is not an array', () => {
    const entries: ConfigEntry[] = [{ rules: { 'no-restricted-syntax': 'off' } }];
    expect(applyJavascriptDialect(entries, javascript)).toEqual(entries);
  });
});

describe('the dialect applied to files', () => {
  const restrictedSyntax = strictPresetConfig(defaultResolvedLayout, {}).filter(
    (entry) => entry.rules?.['no-restricted-syntax'] !== undefined,
  );
  const linter = new Linter({ configType: 'flat' });
  const config = applyJavascriptDialect(restrictedSyntax, javascript);

  function messages(filename: string, code: string) {
    return linter
      .verify(code, config.filter(isLinterConfig), { filename })
      .filter(({ ruleId }) => ruleId === 'no-restricted-syntax')
      .map(({ message }) => message);
  }

  const domain = 'src/main/features/orders/domain';

  it('allows a CommonJS export from domain code', () => {
    expect(
      messages(`${domain}/total.cjs`, 'function total() {}\nmodule.exports = { total };'),
    ).toEqual([]);
    expect(messages(`${domain}/total.js`, 'function total() {}\nexports.total = total;')).toEqual(
      [],
    );
    expect(
      messages(`${domain}/total.js`, 'function total() {}\nmodule.exports.total = total;'),
    ).toEqual([]);
  });

  it('still rejects any other property assignment in domain code', () => {
    expect(messages(`${domain}/total.js`, 'function bump(order) { order.count = 1; }')).toEqual([
      'domain/ code does not assign to properties: return a new object with spread, e.g. { ...value, field }.',
    ]);
  });

  it('keeps the TypeScript rules for .ts files of a JavaScript project', () => {
    const typescript = messages(`${domain}/mode.ts`, 'export enum Mode { On }');
    const plainJavascript = messages(`${domain}/mode.js`, 'export const mode = 1;');
    expect(typescript).toEqual([
      "Do not declare an `enum`. Use a union of string literals: `type Mode = 'read' | 'write'`.",
    ]);
    expect(plainJavascript).toEqual([]);
  });
});

describe('scriptRuleEntries', () => {
  it('turns on the rules typescript-eslint enables for TypeScript files only', () => {
    expect(scriptRuleEntries(['src/**/*.js'])).toEqual([
      { files: ['src/**/*.js'], rules: JAVASCRIPT_ONLY_RULES },
    ]);
  });
});
