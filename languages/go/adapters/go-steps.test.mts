import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../core/diff/git/test-support/git-repository.mts';
import { createGoContext, readFormatReport, runGoSteps } from './go-steps.mts';
import type { Spawn } from './go-types.mts';

const { temporaryRoot } = useGitFixtures();

function context(spawn: Spawn) {
  const root = temporaryRoot('go-steps-');
  writeFileSync(path.join(root, 'inspect.json'), '{}');
  return createGoContext({
    projectRoot: root,
    reportRoot: root,
    spawn,
    environment: { XDG_CACHE_HOME: temporaryRoot('go-cache-') },
  });
}

describe('the Go steps', () => {
  it('needs no environment to build a context', () => {
    const bare = createGoContext({ projectRoot: '/nowhere', reportRoot: '/nowhere' });
    expect([bare.environment, bare.analyzerDeadlineMs]).toEqual([{}, undefined]);
  });

  it('runs nothing for a part it does not have', () => {
    expect(
      runGoSteps(
        context(() => ({ status: 1 })),
        'lint',
      ),
    ).toEqual([]);
  });

  it('formats no file of a module without sources', () => {
    const run = context(() => ({ status: 0, stdout: '' }));
    runGoSteps(run, 'go');
    expect(readFormatReport(run.reportRoot)).toEqual({ gofmt: [] });
  });

  it('reports a failure that is not an error object as a failed run', () => {
    const thrown: unknown = 'out of memory';
    const throwing = context(() => {
      throw thrown;
    });
    expect(runGoSteps(throwing, 'go')[0]).toEqual({ rule: 'go-failed', message: 'out of memory' });
  });
});

describe('go env that prints nothing', () => {
  it('leaves the project with no flags of its own', () => {
    const run = context(() => ({ status: 0 }));
    runGoSteps(run, 'go');
    expect(run.projectGoFlags).toBe('');
  });
});
