import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { goCoverageFindings } from './go-coverage.mts';

const { temporaryRoot } = useGitFixtures();
const at = (line: number, column: number) => ({ line, column });
const BRANCH = {
  file: 'grade.go',
  function: 'Grade',
  at: at(3, 2),
  arms: [{ label: 'the if body', from: at(3, 16), to: at(3, 16) }],
};
const PROFILE = 'mode: count\nexample.com/shop/grade.go:3.16,4.3 1 0\n';

function project(profile: string | undefined) {
  const projectRoot = temporaryRoot('go-coverage-');
  writeFileSync(path.join(projectRoot, 'go.mod'), 'module example.com/shop\n');
  if (profile !== undefined) {
    writeFileSync(path.join(projectRoot, 'coverage.out'), profile);
  }
  return { projectRoot, reportRoot: projectRoot };
}

function findings(profile: string | undefined, buildFailures: readonly string[] = []) {
  return goCoverageFindings(project(profile), {
    report: { branches: [BRANCH, BRANCH], functions: [] },
    testRun: { failures: [], buildFailures },
  });
}

describe('Go coverage of a project', () => {
  it('reports nothing when no test wrote a profile', () => {
    expect(findings(undefined)).toEqual([]);
  });

  it('leaves out the root package when it does not build', () => {
    expect(findings(PROFILE, ['example.com/shop'])).toEqual([]);
  });

  it('leaves out a subpackage that does not build', () => {
    const branch = { ...BRANCH, file: 'price/grade.go' };
    const profile = 'mode: count\nexample.com/shop/price/grade.go:3.16,4.3 1 0\n';
    expect(
      goCoverageFindings(project(profile), {
        report: { branches: [branch], functions: [] },
        testRun: { failures: [], buildFailures: ['example.com/shop/price'] },
      }),
    ).toEqual([]);
  });

  it('has no source to report for a file that is gone', () => {
    expect(findings(PROFILE)).toEqual([]);
  });
});
