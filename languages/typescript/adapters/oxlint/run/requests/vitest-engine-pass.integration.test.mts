import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { spawnJsonAsync } from '../../oxlint-process.mts';
import { createProject, lintProject } from '../../test-support/oxlint-project.mts';
import {
  removedAfterAll,
  reportedLines,
  writeStubEngine,
} from '../../test-support/engine-stub.mts';

type Runner = {
  readonly name: string;
  readonly pluginPackage: string;
  readonly validExpect: string;
  readonly unparsedFile: string;
};

const RUNNERS: readonly Runner[] = [
  {
    name: 'vitest',
    pluginPackage: '@vitest/eslint-plugin',
    validExpect: "['error', { maxArgs: 2 }]",
    unparsedFile: 'scopes.test.ts',
  },
  {
    name: 'jest',
    pluginPackage: 'eslint-plugin-jest',
    validExpect: "'error'",
    unparsedFile: 'imports.test.ts',
  },
];

const RULE_NAMES = [
  'expect-expect',
  'no-conditional-expect',
  'no-conditional-in-test',
  'no-identical-title',
  'valid-expect',
  'no-focused-tests',
];

const FOCUSED = "describe.only('suite', () => {\n  it('focused', { only: true }, () => {});\n});\n";

const STUB_MESSAGE = 'from the engine';

function policyOf({ name, pluginPackage, validExpect }: Runner): string {
  return [
    `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
    `import ${name} from ${JSON.stringify(import.meta.resolve(pluginPackage))};`,
    'export default [',
    '  {',
    "    files: ['src/**/*.ts'],",
    '    languageOptions: { parser: tseslint.parser },',
    `    plugins: { ${name} },`,
    '    rules: {',
    `      '${name}/expect-expect': ['error', { assertFunctionNames: ['expect', 'assert'] }],`,
    `      '${name}/no-conditional-expect': 'error',`,
    `      '${name}/no-conditional-in-test': 'error',`,
    `      '${name}/no-identical-title': 'error',`,
    `      '${name}/valid-expect': ${validExpect},`,
    `      '${name}/no-focused-tests': 'error',`,
    '    },',
    '  },',
    '];',
  ].join('\n');
}

function projectOf(runner: Runner): string {
  const fixtures = new URL(
    `../../../../../../engine/tests/fixtures/typescript-${runner.name}/`,
    import.meta.url,
  );
  const fixture = (file: string): string => readFileSync(new URL(file, fixtures), 'utf8');
  const root = createProject(`nitpicker-${runner.name}-engine-`, {
    'policy.mjs': policyOf(runner),
    'package.json': JSON.stringify({ name: 'app' }),
    'src/structure.test.ts': fixture('structure.test.ts'),
    'src/expects.test.ts': fixture('expects.test.ts'),
    [`src/${runner.unparsedFile}`]: fixture(runner.unparsedFile),
    'src/focused.test.ts': FOCUSED,
  });
  removedAfterAll(root);
  return root;
}

describe.each(RUNNERS)('$name plugin rules handed to the engine', (runner) => {
  const rules = new Set(RULE_NAMES.map((rule) => `${runner.name}/${rule}`));
  const expectExpect = `${runner.name}/expect-expect`;
  const root = projectOf(runner);
  const stub = writeStubEngine(root, [
    ['src/structure.test.ts', expectExpect, 1, 1, STUB_MESSAGE, 1, 2],
    [`src/${runner.unparsedFile}`, '!parse', 1, 1, ''],
  ]);

  async function reported(engine: string): Promise<string[]> {
    const lines = await reportedLines(
      { root, patterns: ['src/**/*.ts'], engine, environment: process.env },
      (file, { ruleId, line, column, endLine, endColumn, message }) =>
        ruleId === undefined || rules.has(ruleId)
          ? [file, line, column, endLine, endColumn, ruleId, message].join(' | ')
          : undefined,
    );
    return lines.sort();
  }

  it.skipIf(findEngine(process.env) === undefined)(
    'get the same report as from the rules in the plugin host',
    async () => {
      const [fromEngine, fromRules] = await Promise.all([
        reported(String(findEngine(process.env))),
        reported('off'),
      ]);

      expect(fromEngine).toEqual(fromRules);
      const found = new Set(fromEngine.map((line) => line.split(' | ')[5]));
      expect([...rules].filter((ruleId) => !found.has(ruleId))).toEqual([]);
    },
  );

  it.skipIf(findEngine(process.env) === undefined)('stage no JavaScript plugin', async () => {
    const plugins: unknown[] = [];
    await lintProject({
      root,
      patterns: ['src/**/*.ts'],
      spawnReport: (argumentList, run) => {
        const config = argumentList[argumentList.indexOf('--config') + 1];
        const text: unknown = JSON.parse(readFileSync(String(config), 'utf8'));
        plugins.push(...[fieldOf(text, 'jsPlugins') ?? []].flat());
        return spawnJsonAsync(argumentList, run);
      },
    });

    expect(plugins).toEqual([]);
  });

  it.skipIf(process.platform === 'win32')(
    'report only the engine rows on the files the engine read, and run the rules on the rest',
    async () => {
      const lines = (await reported(stub)).filter((line) => line.includes(expectExpect));
      const files = new Set(lines.map((line) => line.split(' | ')[0]));

      expect(lines.filter((line) => line.startsWith('structure.test.ts'))).toEqual([
        `structure.test.ts | 1 | 1 | 1 | 2 | ${expectExpect} | ${STUB_MESSAGE}`,
      ]);
      expect(files.has(runner.unparsedFile)).toBe(true);
      expect(lines.filter((line) => line.includes(STUB_MESSAGE))).toHaveLength(1);
    },
  );
});
