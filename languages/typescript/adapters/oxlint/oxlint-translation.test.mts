import { mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { firstOf } from '../eslint/test-support/finding-comparison.mts';
import { eslintShapedResults, UnmappedDiagnosticError } from './oxlint-diagnostics.mts';
import type { OxlintPlan } from './plan/oxlint-shapes.mts';
import {
  escapeGlob,
  messageIdResolver,
  nativeRuleIndex,
  PARITY_BRIDGED_RULES,
  rejectedRuleIds,
  reportedRuleKey,
  translatePlan,
  translateRule,
} from './oxlint-translation.mts';

const nativeRules = nativeRuleIndex([
  { scope: 'eslint', value: 'no-debugger', type_aware: false },
  { scope: 'eslint', value: 'no-unused-vars', type_aware: false },
  { scope: 'typescript', value: 'no-floating-promises', type_aware: true },
  { scope: 'vitest', value: 'expect-expect', type_aware: false },
]);

describe('translateRule', () => {
  it('runs core, typescript-eslint and vitest rules on their oxlint ports', () => {
    expect(translateRule('no-debugger', { nativeRules })).toEqual({
      name: 'eslint/no-debugger',
      typeAware: false,
    });
    expect(translateRule('@typescript-eslint/no-floating-promises', { nativeRules })).toEqual({
      name: 'typescript/no-floating-promises',
      typeAware: true,
    });
    expect(translateRule('@typescript-eslint/no-unused-vars', { nativeRules }).name).toBe(
      'eslint/no-unused-vars',
    );
    expect(translateRule('vitest/expect-expect', { nativeRules }).name).toBe(
      'vitest/expect-expect',
    );
  });

  it('loads rules oxlint lacks from their ESLint plugin under a prefixed name', () => {
    expect(translateRule('nitpicker/no-comments', { nativeRules })).toEqual({
      name: 'js-nitpicker/no-comments',
      plugin: { namespace: 'nitpicker', alias: 'js-nitpicker' },
      typeAware: false,
    });
    expect(translateRule('no-restricted-syntax', { nativeRules }).plugin).toEqual({
      namespace: '',
      alias: 'js-eslint-core',
    });
    expect(translateRule('@typescript-eslint/naming-convention', { nativeRules }).plugin).toEqual({
      namespace: '@typescript-eslint',
      alias: 'js-typescript-eslint',
    });
  });

  it.each([
    ['jest/expect-expect', 'js-jest', 'jest'],
    ['node-test/no-focused-tests', 'js-node-test', 'node-test'],
    ['mocha/no-identical-title', 'js-mocha', 'mocha'],
  ])('bridges %s as the ESLint rule, never as an oxlint port', (ruleId, alias, namespace) => {
    const withPorts = nativeRuleIndex([
      { scope: 'jest', value: 'expect-expect', type_aware: false },
      { scope: 'jest', value: 'no-focused-tests', type_aware: false },
      { scope: 'mocha', value: 'no-identical-title', type_aware: false },
    ]);

    const translated = translateRule(ruleId, { nativeRules: withPorts });

    expect(translated.name).toBe(`${alias}/${ruleId.slice(ruleId.indexOf('/') + 1)}`);
    expect(translated.plugin).toEqual({ namespace, alias });
  });

  it.each([
    'jest/no-interpolation-in-snapshots',
    'jest/no-restricted-matchers',
    'jest/no-unneeded-async-expect-function',
    'jest/prefer-called-with',
    'jest/require-to-throw-message',
  ])('runs %s on its oxlint port, which reports what the plugin does', (ruleId) => {
    const rule = ruleId.slice(ruleId.indexOf('/') + 1);
    const withPort = nativeRuleIndex([{ scope: 'jest', value: rule, type_aware: false }]);

    expect(translateRule(ruleId, { nativeRules: withPort })).toEqual({
      name: ruleId,
      typeAware: false,
    });
    expect(translateRule(ruleId, { nativeRules }).plugin).toEqual({
      namespace: 'jest',
      alias: 'js-jest',
    });
  });

  it('loads a rule from its ESLint plugin when asked to, even if oxlint has a port', () => {
    const bridgedRules = new Set(['vitest/expect-expect']);
    expect(translateRule('vitest/expect-expect', { nativeRules, bridgedRules }).name).toBe(
      'js-vitest/expect-expect',
    );
  });
});

describe('translatePlan', () => {
  const plan: OxlintPlan = {
    groups: [
      {
        files: ['src/a.ts'],
        globals: { process: 'readonly' },
        rules: {
          'no-debugger': [2],
          'no-unused-vars': [2, { args: 'after-used' }],
          'functional/prefer-immutable-types': [2],
          'nitpicker/no-comments': [1],
        },
      },
    ],
    typedPluginRules: ['functional/prefer-immutable-types'],
    noInlineConfig: [],
    ruleMessages: {},
    nativeRules: [],
  };

  it('writes one override per group with oxlint names, severities and globals', () => {
    const translated = translatePlan(plan, { nativeRules, bridgedRules: PARITY_BRIDGED_RULES });

    expect(translated.partitions.map(({ overrides }) => overrides)).toEqual([
      [
        {
          files: ['src/a.ts'],
          globals: { process: 'readonly' },
          rules: {
            'eslint/no-debugger': 'error',
            'eslint/no-unused-vars': [
              'error',
              {
                argsIgnorePattern: '[^\\s\\S]',
                varsIgnorePattern: '[^\\s\\S]',
                caughtErrorsIgnorePattern: '[^\\s\\S]',
                destructuredArrayIgnorePattern: '[^\\s\\S]',
                args: 'after-used',
              },
            ],
            'js-nitpicker/no-comments': 'warn',
          },
        },
      ],
    ]);
    expect(translated.plugins).toEqual([
      { namespace: 'nitpicker', alias: 'js-nitpicker', ruleNames: ['no-comments'] },
    ]);
    expect([...translated.typeAwareRules]).toEqual([]);
  });

  it('takes a bare severity as well as a list and refuses an unknown one', () => {
    const planWith = (setting: unknown): OxlintPlan => ({
      ...plan,
      groups: [{ files: ['a.ts'], rules: { 'no-debugger': setting } }],
    });
    const bridgedRules = new Set<string>();

    expect(
      translatePlan(planWith(2), { nativeRules, bridgedRules }).partitions.map(
        ({ overrides }) => overrides,
      ),
    ).toEqual([[{ files: ['a.ts'], globals: {}, rules: { 'eslint/no-debugger': 'error' } }]]);
    expect(() => translatePlan(planWith('bogus'), { nativeRules, bridgedRules })).toThrow(
      'Unsupported ESLint rule severity: bogus',
    );
  });

  it('splits groups with different settings into separate configs', () => {
    const settings = { 'testing-library/utils-module': 'test-utils' };
    const translated = translatePlan(
      {
        groups: [
          { files: ['a.ts'], rules: { 'no-debugger': [2] }, settings: {} },
          { files: ['b.ts'], rules: { 'no-debugger': [2] }, settings },
          { files: ['c.ts'], rules: { 'no-debugger': [2] }, settings: {} },
        ],
        typedPluginRules: [],
        noInlineConfig: [],
        ruleMessages: {},
        nativeRules: [],
      },
      { nativeRules, bridgedRules: new Set() },
    );

    expect(translated.partitions.map((partition) => [partition.settings, partition.files])).toEqual(
      [
        [{}, ['a.ts', 'c.ts']],
        [settings, ['b.ts']],
      ],
    );
  });

  it('keeps files that need no plugin out of the config that loads the plugins', () => {
    const translated = translatePlan(
      {
        ...plan,
        groups: [
          { files: ['a.ts'], rules: { 'no-debugger': [2] } },
          { files: ['b.ts'], rules: { 'no-debugger': [2], 'nitpicker/no-comments': [2] } },
          { files: ['c.ts'], rules: { 'no-debugger': [2] } },
          { files: ['d.ts'], rules: { 'nitpicker/no-comments': [2] }, settings: {} },
        ],
      },
      { nativeRules, bridgedRules: new Set() },
    );

    expect(translated.partitions.map(({ files }) => files)).toEqual([
      ['a.ts', 'c.ts'],
      ['b.ts', 'd.ts'],
    ]);
  });

  it('leaves type-aware plugin rules oxlint cannot run to ESLint', () => {
    const translated = translatePlan(plan, { nativeRules, bridgedRules: new Set() });

    expect(translated.residual).toEqual([
      { files: ['src/a.ts'], rules: ['functional/prefer-immutable-types'] },
    ]);
  });

  it('maps reported oxlint names back to the ESLint rule ids', () => {
    const { ruleNames } = translatePlan(plan, { nativeRules, bridgedRules: new Set() });

    expect(ruleNames.get(reportedRuleKey('eslint(no-debugger)') ?? '')).toBe('no-debugger');
    expect(ruleNames.get(reportedRuleKey('js-nitpicker(no-comments)') ?? '')).toBe(
      'nitpicker/no-comments',
    );
    expect(reportedRuleKey(undefined)).toBeUndefined();
  });
});

describe('rejectedRuleIds', () => {
  it('names the ESLint rules whose options oxlint refused', () => {
    const ruleNames = new Map([
      ['eslint/preserve-caught-error', 'preserve-caught-error'],
      ['eslint/no-debugger', 'no-debugger'],
    ]);

    expect(
      rejectedRuleIds(
        'x Invalid configuration for rule `preserve-caught-error`:\n  unknown field',
        ruleNames,
      ),
    ).toEqual(['preserve-caught-error']);
    expect(rejectedRuleIds('Failed to parse', ruleNames)).toEqual([]);
  });
});

describe('escapeGlob', () => {
  it('matches a file name with glob characters literally', () => {
    expect(escapeGlob('src/[id]/page{1}.ts')).toBe('src/\\[id\\]/page\\{1\\}.ts');
  });
});

describe('messageIdResolver', () => {
  const messageIdOf = messageIdResolver({
    'no-restricted-syntax': { restrictedSyntax: '{{message}}' },
    'nitpicker/size': {
      tooLong: "Function '{{name}}' has {{count}} lines.",
      tooLongAnonymous: 'Function has {{count}} lines.',
    },
  });

  it('recovers the ESLint message id from the reported text', () => {
    expect(messageIdOf('no-restricted-syntax', 'Use a for...of loop.')).toBe('restrictedSyntax');
    expect(messageIdOf('nitpicker/size', "Function 'a.b' has 40 lines.")).toBe('tooLong');
    expect(messageIdOf('nitpicker/size', 'Function has 40 lines.')).toBe('tooLongAnonymous');
  });

  it('skips a rule that has no messages', () => {
    const resolver = messageIdResolver({ 'nitpicker/silent': undefined });

    expect(resolver('nitpicker/silent', 'Anything.')).toBeUndefined();
  });

  it('leaves the id out when no template of the rule matches', () => {
    expect(messageIdOf('nitpicker/size', 'Something else.')).toBeUndefined();
    expect(messageIdOf('eslint/no-debugger', 'Unexpected debugger statement.')).toBeUndefined();
  });
});

describe('eslintShapedResults', () => {
  const stage = mkdtempSync(path.join(tmpdir(), 'nitpicker-oxlint-diagnostics-'));
  writeFileSync(path.join(stage, 'a.ts'), 'export const roll = Math.random();\n');

  afterAll(() => {
    rmSync(stage, { recursive: true, force: true });
  });

  it("keeps the plain unused-private rule to `#` members, as ESLint's own rule does", () => {
    const source = 'class A {\n  #kept = 1;\n  private dropped = 2;\n}\n';
    writeFileSync(path.join(stage, 'members.ts'), source);
    const diagnostics = ['#kept', 'dropped'].map((name) => ({
      filename: 'members.ts',
      code: 'eslint(no-unused-private-class-members)',
      message: `'${name}' is defined but never used.`,
      labels: [{ span: { offset: source.indexOf(name), length: name.length } }],
    }));
    const naming = {
      ruleNames: new Map([
        ['eslint/no-unused-private-class-members', 'no-unused-private-class-members'],
      ]),
      messageIdOf: () => undefined,
      ruleMessages: {},
      neutralized: new Map(),
    };

    const results = eslintShapedResults(stage, diagnostics, { naming, listed: ['members.ts'] });

    expect(firstOf(results).messages.map(({ line }) => line)).toEqual([2]);
  });

  function shaped(diagnostic: { code: string; message: string; help?: string }) {
    const naming = {
      ruleNames: new Map([
        ['eslint/no-restricted-properties', 'no-restricted-properties'],
        ['eslint/no-restricted-globals', 'no-restricted-globals'],
      ]),
      messageIdOf: () => undefined,
      ruleMessages: {},
      neutralized: new Map(),
    };
    const labels = [{ span: { offset: 20, length: 11 } }];
    const results = eslintShapedResults(stage, [{ filename: 'a.ts', labels, ...diagnostic }], {
      naming,
      listed: ['a.ts'],
    });
    return firstOf(firstOf(results).messages).message;
  }

  it('keeps the configured message that oxlint moves into the help of a restricted property', () => {
    expect(
      shaped({
        code: 'eslint(no-restricted-properties)',
        message: "'Math.random' is restricted from being used.",
        help: 'Use crypto.randomUUID().',
      }),
    ).toBe("'Math.random' is restricted from being used. Use crypto.randomUUID().");
  });

  it('leaves out a reported file outside the stage that no listed file links to', () => {
    const naming = {
      ruleNames: new Map([['eslint/no-debugger', 'no-debugger']]),
      messageIdOf: () => undefined,
      ruleMessages: {},
      neutralized: new Map(),
    };
    const outside = { filename: '../a.ts', code: 'eslint(no-debugger)', message: 'x' };
    const inside = { filename: 'a.ts', code: 'eslint(no-debugger)', message: 'y' };
    const results = eslintShapedResults(stage, [outside, inside], { naming, listed: ['a.ts'] });

    expect(results.map(({ filePath, messages }) => [filePath, messages.length])).toEqual([
      ['a.ts', 1],
    ]);
  });

  it('reports a file oxlint names by its real path once under every listed link to it', () => {
    const target = mkdtempSync(path.join(tmpdir(), 'nitpicker-oxlint-linked-'));
    writeFileSync(path.join(target, 'b.ts'), 'debugger;\n');
    symlinkSync(path.join(target, 'b.ts'), path.join(stage, 'b.ts'));
    const naming = {
      ruleNames: new Map([['eslint/no-debugger', 'no-debugger']]),
      messageIdOf: () => undefined,
      ruleMessages: {},
      neutralized: new Map(),
    };
    const labels = [{ span: { offset: 0, length: 9 } }];
    const diagnostic = { code: 'eslint(no-debugger)', message: 'debugger', labels };
    const filename = path.join(realpathSync(target), 'b.ts');
    const both = [
      { filename, ...diagnostic },
      { filename: 'b.ts', ...diagnostic },
    ];
    const results = eslintShapedResults(stage, both, { naming, listed: ['a.ts', 'b.ts'] });
    rmSync(target, { recursive: true, force: true });

    expect(
      results.map(({ filePath, messages }) => [filePath, messages.map(({ ruleId }) => ruleId)]),
    ).toEqual([['b.ts', ['no-debugger']]]);
  });

  it('leaves the generic help of other rules out', () => {
    expect(
      shaped({
        code: 'eslint(no-restricted-globals)',
        message: "Unexpected use of 'name'. Write window.name.",
        help: 'Use a local variable or function parameter instead of the restricted global.',
      }),
    ).toBe("Unexpected use of 'name'. Write window.name.");
  });

  it.each([
    ['without help', undefined, 'bad config'],
    ['with help', 'Fix it.', 'bad config Fix it.'],
  ])('rejects a tsconfig error %s', (_name, help, text) => {
    const diagnostic = {
      filename: 'a.ts',
      code: 'typescript(tsconfig-error)',
      message: 'bad config',
    };
    const rejected = () =>
      eslintShapedResults(stage, [{ ...diagnostic, ...(help === undefined ? {} : { help }) }], {
        naming: {
          ruleNames: new Map(),
          messageIdOf: () => undefined,
          ruleMessages: {},
          neutralized: new Map(),
        },
        listed: ['a.ts'],
      });

    expect(rejected).toThrow(
      'oxlint rejected the tsconfig nitpicker derives from the project tsconfig, ' +
        `so it ran no type-aware lint rule: ${text.replace(/\.$/u, '')}.`,
    );
  });

  it.each([
    ['without help', undefined, 'oxlint reported eslint(mystery): Odd.'],
    ['with help', 'Try this.', 'oxlint reported eslint(mystery): Odd. Try this.'],
  ])('refuses a diagnostic of an unknown rule %s', (_name, help, text) => {
    const run = () =>
      shaped({ code: 'eslint(mystery)', message: 'Odd.', ...(help === undefined ? {} : { help }) });

    expect(run).toThrow(new UnmappedDiagnosticError(text));
  });

  it('locates a diagnostic after every kind of line break', () => {
    const source = "a = '\u2013';\u2029b;\u2028\r\nc;\rdebugger;\n";
    const lined = mkdtempSync(path.join(tmpdir(), 'nitpicker-oxlint-lines-'));
    writeFileSync(path.join(lined, 'c.ts'), source);
    const naming = {
      ruleNames: new Map([['eslint/no-debugger', 'no-debugger']]),
      messageIdOf: () => undefined,
      ruleMessages: {},
      neutralized: new Map(),
    };
    const offset = Buffer.from(source).indexOf('debugger');
    const labels = [{ span: { offset, length: 8 } }];
    const diagnostic = { filename: 'c.ts', code: 'eslint(no-debugger)', message: 'x', labels };
    const results = eslintShapedResults(lined, [diagnostic], { naming, listed: ['c.ts'] });
    rmSync(lined, { recursive: true, force: true });

    expect(
      results.flatMap(({ messages }) => messages.map(({ line, column }) => [line, column])),
    ).toEqual([[5, 1]]);
  });
});
