import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../../shared/engine/engine-binary.mts';
import { createProject, presetModule } from '../../../test-support/oxlint-project.mts';
import {
  removedAfterAll,
  reportedLines,
  writeStubEngine,
} from '../../../test-support/engine-stub.mts';

const FIXTURES = new URL(
  '../../../../../../../engine/tests/fixtures/typescript-jsx-a11y/',
  import.meta.url,
);

const policyWith = (settings: string) =>
  [
    `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
    `import { reactPlugins, accessibilityRuleOptions } from ${presetModule('eslint-config/react/react-plugins.mjs')};`,
    'const base = {',
    '  languageOptions: { parser: tseslint.parser, parserOptions: { ecmaFeatures: { jsx: true } } },',
    "  plugins: { 'jsx-a11y': reactPlugins['jsx-a11y'] },",
    '};',
    'export default [',
    "  { ...base, files: ['src/**/*.tsx'], rules: accessibilityRuleOptions },",
    settings,
    '];',
  ].join('\n');
const MAPPED =
  "  { files: ['src/**'], settings: { 'jsx-a11y-x': { components: { Image: 'img' } } } },";

function fixture(name: string): string {
  return readFileSync(new URL(name, FIXTURES), 'utf8');
}

const root = createProject('nitpicker-jsx-a11y-engine-', {
  'policy.mjs': policyWith(''),
  'package.json': JSON.stringify({ name: 'app' }),
  'src/aria.tsx': fixture('aria.tsx'),
  'src/content.tsx': fixture('content.tsx'),
  'src/forms.tsx': fixture('forms.tsx'),
  'src/interactions.tsx': fixture('interactions.tsx'),
  'src/tabbing.tsx': fixture('tabbing.tsx'),
});
const mapped = createProject('nitpicker-jsx-a11y-settings-', {
  'policy.mjs': policyWith(MAPPED),
  'package.json': JSON.stringify({ name: 'app' }),
  'src/images.tsx': '<Image src="a.png" />;\n<img src="b.png" />;\n',
});

removedAfterAll(root);
removedAfterAll(mapped);

const KNOWN_TAG_OVER_ROLE_DIFFERENCES = 20;

async function engineRules(project: string): Promise<string[]> {
  const argumentsFile = path.join(project, 'engine-arguments.txt');
  const listFile = path.join(project, 'engine-files.tsv');
  await reported(writeStubEngine(project, [], { argumentsFile, listFile }), project);
  const given = existsSync(argumentsFile) ? readFileSync(argumentsFile, 'utf8').split(' ') : [];
  const rules = given[given.indexOf('--rules') + 1] ?? '';
  return rules.split(',').filter((rule) => rule.startsWith('jsx-a11y/'));
}

async function reported(engine: string, project = root): Promise<string[]> {
  const lines = await reportedLines(
    { root: project, patterns: ['src/**/*.tsx'], engine, environment: process.env },
    (file, { ruleId, line, column, endLine, endColumn, message }) =>
      ruleId?.startsWith('jsx-a11y/') === true
        ? [file, line, column, endLine, endColumn, ruleId, message].join(' | ')
        : undefined,
  );
  return lines.sort();
}

describe('jsx-a11y rules handed to the engine', () => {
  it.skipIf(findEngine(process.env) === undefined)(
    "gets the plugin's report from the engine, but prefer-tag-over-role on components (a known difference)",
    async () => {
      const [fromEngine, fromRules] = await Promise.all([
        reported(String(findEngine(process.env))),
        reported('off'),
      ]);

      const onlyFromRules = fromRules.filter((line) => !fromEngine.includes(line));

      expect(fromEngine.filter((line) => !fromRules.includes(line))).toEqual([]);
      expect(new Set(onlyFromRules.map((line) => line.split(' | ')[5]))).toEqual(
        new Set(['jsx-a11y/prefer-tag-over-role']),
      );
      expect(onlyFromRules).toHaveLength(KNOWN_TAG_OVER_ROLE_DIFFERENCES);
      expect(fromEngine.length).toBeGreaterThan(500);
    },
  );

  it('hands the engine every preset rule, and none when a group gives jsx-a11y-x settings', async () => {
    expect(await engineRules(root)).toHaveLength(35);
    expect(await engineRules(mapped)).toEqual([]);
    expect(await reported('off', mapped)).toHaveLength(2);
  });
});
