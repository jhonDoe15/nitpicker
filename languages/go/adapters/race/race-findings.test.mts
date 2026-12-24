import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { raceCheckFindings, withoutRaceOnlyFailures } from './race-findings.mts';
import { writeRaceCheck } from './race-run.mts';
import { createGoContext } from '../go-steps.mts';

const { temporaryRoot } = useGitFixtures();
const PACKAGE = 'example.com/shop';
const failure = (id: string) => ({ id, package: PACKAGE, output: '' });

function checked(raceOnly?: readonly { id: string; package: string }[]) {
  const root = temporaryRoot('go-race-');
  writeRaceCheck(createGoContext({ projectRoot: root, reportRoot: root, environment: {} }), {
    checked: true,
    ...(raceOnly === undefined ? {} : { raceOnly }),
  });
  return { projectRoot: root, reportRoot: root };
}

describe('failures only the race detector saw', () => {
  const raceOnly = [failure(`${PACKAGE}.TestTally`), failure(PACKAGE)];

  it('are dropped from the test run', () => {
    const run = { failures: [failure(`${PACKAGE}.TestTally`), failure(`${PACKAGE}.TestOther`)] };
    expect(withoutRaceOnlyFailures(run, checked(raceOnly).reportRoot).failures).toEqual([
      failure(`${PACKAGE}.TestOther`),
    ]);
  });

  it('are named per package, when the package raced without a report', () => {
    const [finding] = raceCheckFindings(checked(raceOnly), { raceOutputs: [] });
    expect(finding?.message).toBe(
      `Data races were not fully checked in ${PACKAGE}: TestTally, ${PACKAGE} failed under -race without a race report and passed without it, so they count as passing. The race detector slows tests down 2 to 20 times; a timeout or a goroutine limit under -race is the usual cause. Run go test -race on the package to see the failure.`,
    );
  });

  it('are explained by a race report of the same package', () => {
    const raceOutputs = [{ package: PACKAGE, test: 'TestTally', output: '' }];
    expect(raceCheckFindings(checked(raceOnly), { raceOutputs })).toEqual([]);
  });

  it('are none when the check recorded none', () => {
    expect(raceCheckFindings(checked(), { raceOutputs: [] })).toEqual([]);
  });
});
