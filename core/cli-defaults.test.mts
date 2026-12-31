import { describe, expect, it, vi } from 'vitest';
import { withCliDefaults } from './cli-defaults.mts';
import { runCli } from './cli.mts';
import { useGitFixtures } from './diff/git/test-support/git-repository.mts';
import { loadLanguages, DEFAULT_PRESET } from './languages/language-table.mts';

await loadLanguages([DEFAULT_PRESET]);

const { createGitRepository } = useGitFixtures();

function output() {
  const chunks: string[] = [];
  return { write: (chunk: string) => chunks.push(chunk), text: () => chunks.join('') };
}

function hostWith(terminal: boolean) {
  const stream = { isTTY: terminal, write: () => true };
  return {
    argv: ['node', 'nitpicker', '-h', '--all'],
    env: { HOME: '/nowhere' },
    stdin: { isTTY: terminal },
    stdout: stream,
    stderr: process.stderr,
  };
}

describe('withCliDefaults', () => {
  it.each([true, false])('takes what is not given from the host, on a terminal %s', (terminal) => {
    const host = hostWith(terminal);

    const cli = withCliDefaults({}, host);

    expect([cli.arguments_, cli.environment, cli.interactive, cli.stdout]).toEqual([
      ['--help', '--all'],
      host.env,
      terminal,
      host.stdout,
    ]);
  });
});

describe('runCli', () => {
  it.each([
    [['changelog', '--no-cache'], 'off'],
    [['changelog'], 'on'],
  ])('turns the Java result store off only without a cache: %j', async (arguments_, expected) => {
    const environment = { NITPICKER_JAVA_RESULT_STORE: 'on' };

    const exitCode = runCli({ arguments_, environment, stdout: output(), stderr: output() });

    expect([await exitCode, environment.NITPICKER_JAVA_RESULT_STORE]).toEqual([
      expect.any(Number),
      expected,
    ]);
  });

  it('names a failure without a message as an unknown error', () => {
    const stderr = output();
    const stdout = {
      write: () => {
        throw new Error('');
      },
    };

    const exitCode = runCli({ arguments_: ['--help'], stdout, stderr });

    expect([exitCode, stderr.text()]).toEqual([2, 'nitpicker failed: unknown error\n']);
  });

  it('looks for the project from the process folder when none is given', async () => {
    const { root } = createGitRepository({ 'package.json': '{ "name": "sample" }' });
    const cwd = vi.spyOn(process, 'cwd').mockReturnValue(root);
    const stderr = output();
    try {
      const exitCode = await runCli({ arguments_: [], stdout: output(), stderr, environment: {} });

      expect([exitCode, cwd.mock.calls.length > 0]).toEqual([2, true]);
    } finally {
      cwd.mockRestore();
    }
  });
});
