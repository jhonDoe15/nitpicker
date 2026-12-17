import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import differences from '../../../../../../engine/tests/expected/typescript-jsx-a11y-differences.json' with { type: 'json' };
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { accessibilityHints } from '../../../../preset/eslint-config/react/rules/accessibility-rules.mts';
import { createProject, presetModule } from '../../test-support/oxlint-project.mts';
import {
  removedAfterAll,
  reportedLines,
  writeStubEngine,
} from '../../test-support/engine-stub.mts';

const FIXTURES = new URL(
  '../../../../../../engine/tests/fixtures/typescript-jsx-a11y/',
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
  'src/differences-cells.tsx': fixture('differences-cells.tsx'),
  'src/differences-handlers.tsx': fixture('differences-handlers.tsx'),
  'src/differences-labels.tsx': fixture('differences-labels.tsx'),
  'src/differences-roles.tsx': fixture('differences-roles.tsx'),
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
    'matches the plugin apart from the engine’s documented omissions',
    async () => {
      const [fromEngine, fromRules] = await Promise.all([
        reported(String(findEngine(process.env))),
        reported('off'),
      ]);

      const hints: Readonly<Record<string, string>> = accessibilityHints;
      const omitted = differences.map(([file, rule, line, column, message, endLine, endColumn]) => {
        const hint = hints[String(rule).replace('jsx-a11y/', '')] ?? '';
        return [file, line, column, endLine, endColumn, rule, String(message) + hint].join(' | ');
      });
      expect([...fromEngine, ...omitted].sort()).toEqual(fromRules);
      expect(fromEngine.length).toBeGreaterThan(500);
    },
  );

  it('hands the engine every preset rule, and none when a group gives jsx-a11y-x settings', async () => {
    expect(await engineRules(root)).toHaveLength(35);
    expect(await engineRules(mapped)).toEqual([]);
    expect(await reported('off', mapped)).toHaveLength(2);
  });
});
