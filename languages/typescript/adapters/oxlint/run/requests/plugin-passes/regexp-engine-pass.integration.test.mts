import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../../shared/engine/engine-binary.mts';
import { createProject, presetModule } from '../../../test-support/oxlint-project.mts';
import { policyPart } from '../../../../../preset/test-support/policy-part.mts';
import { removedAfterAll, reportedRows } from '../../../test-support/engine-stub.mts';

const FIXTURES = new URL(
  '../../../../../../../engine/tests/fixtures/typescript-regexp/',
  import.meta.url,
);

const regexpRules = Object.fromEntries(
  (await policyPart(['production-policy']))
    .flatMap(({ rules }) => Object.entries(rules ?? {}))
    .filter(([rule]) => rule.startsWith('regexp/')),
);

const policy = [
  `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
  `import { regexpPlugin } from ${presetModule('eslint-config/regexp/regexp-plugin.mjs')};`,
  'const base = { languageOptions: { parser: tseslint.parser }, plugins: { regexp: regexpPlugin } };',
  'export default [',
  `  { ...base, files: ['src/**/*.{js,ts}'], rules: ${JSON.stringify(regexpRules)} },`,
  "  { files: ['src/browser/**'], languageOptions: { globals: { window: 'readonly', self: 'readonly' } } },",
  '];',
].join('\n');

const ASTRAL = /\p{Extended_Pictographic}/u;

function fixture(name: string): string {
  const lines = readFileSync(new URL(name, FIXTURES), 'utf8').split('\n');
  return lines.filter((line) => !ASTRAL.test(line)).join('\n');
}

const root = createProject('nitpicker-regexp-engine-', {
  'policy.mjs': policy,
  'package.json': JSON.stringify({ name: 'app' }),
  'src/patterns.js': fixture('patterns.js'),
  'src/sources.js': fixture('sources.js'),
  'src/typed.ts': fixture('typed.ts'),
  'src/handback.js': fixture('handback.js'),
  'src/browser/window.js': fixture('sources.js'),
});

removedAfterAll(root);

async function reported(engine: string): Promise<string[]> {
  return reportedRows(
    { root, patterns: ['src/**/*.{js,ts}'], engine, environment: process.env },
    (ruleId) => ruleId?.startsWith('regexp/') === true,
  );
}

describe('regexp rules handed to the engine', () => {
  it.skipIf(findEngine(process.env) === undefined)(
    'gets the same report from the engine as from the plugin',
    async () => {
      const [fromEngine, fromRules] = await Promise.all([
        reported(String(findEngine(process.env))),
        reported('off'),
      ]);

      expect(fromEngine).toEqual(fromRules);
      expect(fromEngine.filter((line) => line.startsWith('window.js')).length).toBeGreaterThan(
        fromEngine.filter((line) => line.startsWith('sources.js')).length,
      );
    },
  );
});
