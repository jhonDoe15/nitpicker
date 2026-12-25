import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { HEAD_POLICY_ENV } from '../../../../../shared/head-policy.mts';
import { isIntegrationTest } from '../../../adapters/slow-tests/integration-tests.mts';
import { resolveLayoutFor } from '../../layout.mts';
import { layoutKnipProductionConfig } from '../../unused-api/test-only/production-config.mts';
import { analyzeTestRuntime } from '../../test-runtime/analyze.mts';
import { TEST_ENGINE_RULES } from '../../eslint-plugin/engine/test-rules/test-rule-facts.mts';
import { isInRootFolder } from './root-paths.mts';

const layout = resolveLayoutFor({ layout: { sourceRoots: ['.'], testRoots: ['.'] } });
const CWD = '/repo/test';

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('a project that is a test root as a whole', () => {
  it('finds a folder of the root from the project folder only', () => {
    const inFolder = (file: string, roots: string[]) =>
      isInRootFolder(file, { roots, folder: 'integration', cwd: CWD });

    expect([
      inFolder(`${CWD}/integration/a.ts`, ['.']),
      inFolder('integration/a.ts', ['.']),
      inFolder(`${CWD}/unit/integration/a.ts`, ['.']),
      inFolder('/repo/integration/a.ts', ['.']),
      inFolder('/repo/test/integration/a.ts', ['test']),
      inFolder(`${CWD}/unit/a.ts`, ['test']),
    ]).toEqual([true, true, false, false, true, false]);
  });

  it('finds its integration tests from the project the engine names, not from where it runs', () => {
    const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-test-root-'));
    const policy = path.join(folder, 'policy.json');
    writeFileSync(policy, JSON.stringify({ layout: { sourceRoots: ['.'], testRoots: ['.'] } }));
    vi.stubEnv(HEAD_POLICY_ENV, policy);
    const facts = new Map(TEST_ENGINE_RULES).get('integration-test-uses-approved-harness')?.facts;

    const found = facts?.(`${CWD}/integration/a.test.ts`, [], { root: CWD, environment: {} });
    rmSync(folder, { recursive: true });

    expect(found?.['integration']).toBe('true');
  });

  it('counts its integration folder as integration tests', () => {
    expect(
      ['integration/db.test.ts', 'unit/db.test.ts'].map((file) => isIntegrationTest(file, layout)),
    ).toEqual([true, false]);
  });

  it('judges no test for running production code', () => {
    const graph = { modules: [{ source: 'unit/a.test.ts', dependencies: [] }] };

    const report = analyzeTestRuntime(graph, { layout });

    expect([report.findings, report.tests, report.exclusions]).toEqual([
      [],
      [],
      ['unit/a.test.ts'],
    ]);
  });

  it('has no production entries for knip', () => {
    const config = layoutKnipProductionConfig(
      { entry: ['index.ts', 'utils/render.ts'], project: [] },
      layout,
    );

    expect(config['entry']).toEqual(['server.js']);
  });
});
