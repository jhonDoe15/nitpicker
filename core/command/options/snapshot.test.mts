import { describe, expect, it } from 'vitest';
import { captureOutput } from '../../diff/reporting/test-support/output-capture.mts';
import { runSnapshotCli } from '../snapshot.mts';

describe('runSnapshotCli', () => {
  it('refuses a snapshot run without analyzers', async () => {
    const output = captureOutput();

    await expect(
      runSnapshotCli({
        options: { analyzerNames: [], ruleFilters: [], details: false, cache: true, staged: false },
        currentProjectRoot: import.meta.dirname,
        analyzers: [],
        quick: undefined,
        configOverrides: [],
        headPolicy: {},
        stdout: output.stdout,
        stderr: output.stderr,
        environment: {},
        runTasks: undefined,
        scope: undefined,
        setupErrors: [],
        additionalToolErrors: [],
        build: { preset: 'typescript', buildTool: undefined },
      }),
    ).rejects.toThrow(new Error('No quality analyzers are configured.'));
  });
});
