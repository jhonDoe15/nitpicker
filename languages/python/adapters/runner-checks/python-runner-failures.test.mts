import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { analyzePythonSnapshot, runPython } from '../python-runner.mts';
import { runPythonTools } from '../python-tools.mts';
import { createFakeProjects } from '../test-support/fake-project.mts';
import { linkSentence } from '../../../../shared/messages/test-support/link-sentence.mts';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';

const { temporaryRoot } = useGitFixtures();
const fakes = createFakeProjects();

function throwsText(): never {
  const thrown: unknown = 'no processes left';
  throw thrown;
}

describe('a runner whose tools fail without an Error', () => {
  it('keeps the thrown text as the message of the mutation failure', () => {
    const root = temporaryRoot('nitpicker-python-thrown-');
    const { findings } = analyzePythonSnapshot({
      part: 'mutation',
      projectRoot: root,
      liveRoot: root,
      settings: { environment: 'path' },
      policy: {},
      spawn: throwsText,
    });

    expect(findings).toEqual([
      {
        tool: 'mutation',
        rule: 'mutation-failed',
        path: '.',
        identity: 'mutation-failed',
        message: `no processes left. ${linkSentence('mutmutFails')}`,
        classification: 'tool-error',
      },
    ]);
  });

  it('keeps the thrown text of each step', () => {
    const { context } = fakes.contextFor(fakes.project(), {}, { quick: true, spawn: throwsText });

    expect(runPythonTools(context)[0]).toEqual({
      rule: 'python-failed',
      message: 'no processes left',
    });
  });
});

describe('running the runner from its arguments', () => {
  it('reports an environment that does not exist with its own spawn', () => {
    const root = temporaryRoot('nitpicker-python-run-');
    const missing = path.join(root, 'nowhere');

    expect(
      runPython(['--project-root', root, '--python-settings', '{"environment":"nowhere"}']),
    ).toEqual({
      findings: [
        {
          tool: 'python',
          rule: 'environment-failed',
          path: '.',
          identity: 'environment-failed',
          message: `No Python environment at ${missing} (${path.join(missing, 'bin')} does not exist): create it, or set "python.environment". ${linkSentence('pythonEnvironment')}`,
          classification: 'tool-error',
        },
      ],
    });
  });
});
