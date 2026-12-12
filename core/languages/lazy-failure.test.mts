import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../diff/git/test-support/git-repository.mts';
import { runCli } from '../cli.mts';
import { parseJson } from '../../shared/values/readers.mts';

const { createGitRepository } = useGitFixtures();

describe('a run that loads its language first', () => {
  it('reports a failure after loading the way a synchronous run does', async () => {
    const { root } = createGitRepository({
      'nitpicker.config.json': '{ "preset": "python" }\n',
      'a.py': 'value = 1\n',
    });
    const stdout: string[] = [];
    const stderr: string[] = [];

    const exitCode = await runCli({
      arguments_: ['--all', '--analyzer', 'nonexistent', '--json'],
      environment: { NO_COLOR: '1' },
      currentProjectRoot: root,
      stdout: { write: (text) => stdout.push(text) },
      stderr: { write: (text) => stderr.push(text) },
      progress: { write: () => undefined },
    });

    const description = stderr
      .join('')
      .replace(/^nitpicker failed: /u, '')
      .trimEnd();

    expect({ exitCode, stderr, json: stdout.map(parseJson) }).toEqual({
      exitCode: 2,
      stderr: [`nitpicker failed: ${description}\n`],
      json: [{ status: 'error', exitCode: 2, error: description }],
    });
  });
});
