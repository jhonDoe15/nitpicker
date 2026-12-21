import { afterEach, describe, expect, it, vi } from 'vitest';
import { commonArguments, withGradleHosts } from './gradle-arguments.mts';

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

describe('withGradleHosts', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  function hostArgumentsOf(): string[] {
    const seen: string[][] = [];
    withGradleHosts({ timeoutMs: 0, warn: { write: () => undefined } }, (hostArguments) => {
      seen.push([...hostArguments]);
    });
    return seen.flat();
  }

  it('hands the engine sessions folder to Gradle when sessions are on', () => {
    vi.stubEnv('NITPICKER_NO_ENGINE_SESSIONS', undefined);
    vi.stubEnv('NITPICKER_ENGINE_SESSIONS', undefined);

    expect(
      hostArgumentsOf().filter((argument) => argument.startsWith('-Pnitpicker.engineSessions=')),
    ).toHaveLength(1);
  });

  it('leaves the sessions out when they are turned off', () => {
    vi.stubEnv('NITPICKER_NO_ENGINE_SESSIONS', '1');

    expect(hostArgumentsOf().filter((argument) => argument.includes('engineSessions'))).toEqual([]);
  });
});
