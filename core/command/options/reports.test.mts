import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { captureOutput } from '../../diff/reporting/test-support/output-capture.mts';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { useTempProjects } from '../../../shared/test-support/temp-projects.mts';
import { locateReport } from '../show/show-reports.mts';
import { runShowCommand } from '../show/show.mts';

const project = useTempProjects('nitpicker-show-reports-');
const { createGitRepository } = useGitFixtures();

describe('nitpicker show', () => {
  it('reads a report without a readable time as older than a dated one', () => {
    const root = project({
      'reports/quality/diff/summary.json': '{}',
      'reports/quality/diff/new-findings.json': '[]',
      'reports/quality/snapshot/summary.json': '{"generatedAt":"2026-01-01T00:00:00.000Z"}',
      'reports/quality/snapshot/findings.json': '[]',
    });

    expect(locateReport(root, { all: false })).toEqual({
      kind: 'snapshot',
      outputRoot: path.join(root, 'reports/quality/snapshot'),
    });
  });

  it('looks for the report of the project around the current folder', () => {
    const { root } = createGitRepository({ 'package.json': '{"name":"here"}\n' });
    mkdirSync(path.join(root, 'empty'));
    writeFileSync(path.join(root, 'empty/keep'), '');
    const output = captureOutput();
    const cwd = vi.spyOn(process, 'cwd').mockReturnValue(path.join(root, 'empty'));

    try {
      const exitCode = runShowCommand({
        arguments_: [],
        environment: {},
        stdout: output.stdout,
        stderr: output.stderr,
        workingDirectory: root,
      });

      expect({ exitCode, stderr: output.stderrText }).toEqual({
        exitCode: 2,
        stderr: `nitpicker show: no report in ${path.join(root, 'reports/quality/diff')}. Run nitpicker first.\n`,
      });
    } finally {
      cwd.mockRestore();
    }
  });
});
