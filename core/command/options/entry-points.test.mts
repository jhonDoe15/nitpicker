import { describe, expect, it, vi } from 'vitest';
import { captureOutput } from '../../diff/reporting/test-support/output-capture.mts';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { runBaseCommand } from '../base.mts';
import { runCheckCli } from '../checks/check-cli.mts';

const { createGitRepository } = useGitFixtures();

describe('commands run from the current folder', () => {
  it('prints the base of the project around the current folder', () => {
    const { root } = createGitRepository({ 'package.json': '{"name":"here"}\n' });
    const output = captureOutput();
    const cwd = vi.spyOn(process, 'cwd').mockReturnValue(root);

    try {
      const exitCode = runBaseCommand({
        arguments_: ['--base', 'HEAD'],
        environment: {},
        stdout: output.stdout,
      });

      expect({ exitCode, stdout: output.stdoutText }).toEqual({ exitCode: 0, stdout: 'HEAD\n' });
    } finally {
      cwd.mockRestore();
    }
  });

  it('reads -h of a check command as --help', async () => {
    const output = captureOutput();

    const exitCode = await runCheckCli({
      argv: ['node', 'x', 'hygiene', '-h'],
      env: {},
      ...output,
    });

    expect(exitCode).toBe(2);
    expect(output.stderrText.split('. See ')[0]).toBe(
      'Hygiene check failed: Invalid hygiene argument: --help',
    );
  });
});
