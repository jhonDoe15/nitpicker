import { describe, expect, it } from 'vitest';
import { commonArguments } from './gradle-arguments.mts';

const REPORT_BASE = '/tmp/reports';

function argumentsWith(reviewPlan: string | undefined): string[] {
  return commonArguments('/project', { environment: {}, reportBase: REPORT_BASE, reviewPlan }, [
    ['-Phost=1'],
    ['-Pkotlin=1'],
  ]).filter((argument) =>
    /^-Pnitpicker\.(reviewPlan|reportDir)=|^-P(host|kotlin)=/u.test(argument),
  );
}

describe('commonArguments', () => {
  it('passes the review plan to Gradle when one was planned', () => {
    expect(argumentsWith('/tmp/plan.json')).toEqual([
      `-Pnitpicker.reportDir=${REPORT_BASE}`,
      '-Phost=1',
      '-Pnitpicker.reviewPlan=/tmp/plan.json',
      '-Pkotlin=1',
    ]);
  });

  it('leaves the review plan out when none was planned', () => {
    expect(argumentsWith(undefined)).toEqual([
      `-Pnitpicker.reportDir=${REPORT_BASE}`,
      '-Phost=1',
      '-Pkotlin=1',
    ]);
  });
});
