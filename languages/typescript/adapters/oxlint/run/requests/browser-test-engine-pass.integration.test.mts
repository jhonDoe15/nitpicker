import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import type { LintMessage } from '../../plan/oxlint-shapes.mts';
import { createProject, presetModule } from '../../test-support/oxlint-project.mts';
import {
  removedAfterAll,
  reportedLines,
  writeStubEngine,
} from '../../test-support/engine-stub.mts';

const FIXTURES = new URL(
  '../../../../../../engine/tests/fixtures/typescript-browser-tests/',
  import.meta.url,
);
const BROWSER_RULES = 'eslint-config/test-honesty/browser-tests/browser-test-rules.mjs';

const policy = [
  `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
  `import { browserTestPlugins, browserTestRuleIds } from ${presetModule(BROWSER_RULES)};`,
  'export default [',
  '  {',
  "    files: ['src/**/*.{js,ts}'],",
  '    languageOptions: { parser: tseslint.parser },',
  '    plugins: browserTestPlugins,',
  "    rules: Object.fromEntries(browserTestRuleIds.map((id) => [id, 'error'])),",
  '  },',
  "  { files: ['src/declared/**'], languageOptions: { globals: { cy: 'readonly' } } },",
  '];',
].join('\n');

function fixture(name: string): string {
  return readFileSync(new URL(name, FIXTURES), 'utf8');
}

const root = createProject('nitpicker-browser-test-engine-', {
  'policy.mjs': policy,
  'package.json': JSON.stringify({ name: 'app' }),
  'src/checkout.spec.ts': fixture('checkout.spec.ts'),
  'src/orders.cy.ts': fixture('orders.cy.ts'),
  'src/search.spec.ts': fixture('search.spec.ts'),
  'src/declared/visit.cy.js': fixture('declared/visit.cy.js'),
  'src/undeclared.cy.js': fixture('declared/visit.cy.js'),
});
const STUB_MESSAGE = 'Do not use cy.pause command (from the engine)';
const stub = writeStubEngine(root, [
  ['src/orders.cy.ts', 'cypress/no-pause', 11, 5, STUB_MESSAGE, 11, 15],
]);

removedAfterAll(root);

function isBrowserTestRule(ruleId: string | undefined): boolean {
  return ruleId?.startsWith('cypress/') === true || ruleId?.startsWith('playwright/') === true;
}

function browserTestLine(file: string, reported: LintMessage): string | undefined {
  const { ruleId, line, column, endLine, endColumn, message } = reported;
  const position = [file, line, column, endLine, endColumn];
  return isBrowserTestRule(ruleId) ? [...position, ruleId, message].join(' | ') : undefined;
}

async function reported(engine: string): Promise<string[]> {
  const request = { root, patterns: ['src/**/*.{js,ts}'], engine, environment: process.env };
  return (await reportedLines(request, browserTestLine)).sort();
}

describe('Cypress and Playwright rules handed to the engine', () => {
  it.skipIf(findEngine(process.env) === undefined)(
    'gets the same report from the engine as from the plugins',
    async () => {
      const [fromEngine, fromRules] = await Promise.all([
        reported(String(findEngine(process.env))),
        reported('off'),
      ]);

      expect(fromEngine).toEqual(fromRules);
      expect(fromEngine.some((line) => line.startsWith('undeclared.cy.js'))).toBe(true);
      expect(
        fromEngine.some((line) => line.startsWith('visit.cy.js') || line.startsWith('search')),
      ).toBe(false);
    },
  );

  it('reports the rows the engine gives for the files it answered', async () => {
    expect(await reported(stub)).toEqual([
      ['orders.cy.ts', 11, 5, 11, 15, 'cypress/no-pause', STUB_MESSAGE].join(' | '),
    ]);
  });
});
