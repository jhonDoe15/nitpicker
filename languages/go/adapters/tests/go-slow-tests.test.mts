import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';
import { goSlowTestFindings } from './go-slow-tests.mts';

const { temporaryRoot } = useGitFixtures();
const PACKAGE = 'example.com/shop/cart';
const SLOW = 'package cart\n\nfunc TestSlow(t *testing.T) {\n}\n';
const TEST = { file: 'cart/cart_test.go', name: 'TestSlow', start: 3, end: 4 };
const RUN = { package: PACKAGE, name: 'TestSlow', outcome: 'passed', seconds: 90 };

function findings({
  goMod = 'module example.com/shop\n',
  run = RUN,
  base,
  retimed = '',
  silent = false,
  sources = { 'cart/cart_test.go': SLOW },
}: {
  goMod?: string;
  run?: typeof RUN;
  base?: { text: string; tests: readonly object[] };
  retimed?: string;
  silent?: boolean;
  sources?: Readonly<Record<string, string>>;
} = {}) {
  const projectRoot = temporaryRoot('go-slow-');
  writeFiles(projectRoot, { 'go.mod': goMod, ...sources });
  const reportRoot = temporaryRoot('go-slow-report-');
  const baselineRoot = base === undefined ? undefined : temporaryRoot('go-slow-base-');
  if (base !== undefined) {
    writeFiles(String(baselineRoot), { 'cart/cart_test.go': base.text });
    writeFileSync(
      path.join(reportRoot, 'inspect-base.json'),
      JSON.stringify({ tests: base.tests }),
    );
  }
  const context = {
    projectRoot,
    reportRoot,
    baselineRoot,
    settings: {},
    snapshot: 'head',
    environment: {},
    spawn: () => ({ status: 0, ...(silent ? {} : { stdout: retimed }) }),
  };
  return goSlowTestFindings(context, { tests: [run] }, { tests: [TEST] });
}

describe('slow Go tests', () => {
  it('reports a slow test of a module', () => {
    expect(findings()).toHaveLength(1);
  });

  it.each([
    ['the module has no path', { goMod: 'go 1.24\n' }],
    ['the package is outside the module', { run: { ...RUN, package: 'other.org/cart' } }],
    ['the package has no such test', { run: { ...RUN, name: 'TestGone' } }],
    ['the test is as it was on the base', { base: { text: SLOW, tests: [TEST] } }],
  ])('says nothing when %s', (_case, input) => {
    expect(findings(input)).toEqual([]);
  });

  it('reports a slow test the base does not have', () => {
    expect(findings({ base: { text: SLOW, tests: [] } })).toHaveLength(1);
  });

  it('times a test again on its own, and takes the faster run', () => {
    const fast = JSON.stringify({
      Action: 'pass',
      Package: PACKAGE,
      Test: 'TestSlow',
      Elapsed: 0.01,
    });
    expect(findings({ retimed: fast })).toEqual([]);
  });
});

describe('a slow Go test whose file or output is absent', () => {
  it('still reports a test of a file that is gone', () => {
    expect(findings({ sources: {} })).toHaveLength(1);
  });

  it('keeps the measured time when the second run prints nothing', () => {
    expect(findings({ silent: true })).toEqual(findings());
  });
});
