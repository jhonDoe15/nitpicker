import { cpSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { expect, it } from 'vitest';
import {
  ANALYZER_NAME,
  createEntryPointAnalyzer,
} from '../../../../languages/typescript/adapters/entry-points.mts';
import { PACKAGE_ROOT } from '../../../tooling/tool-resolution.mts';
import { type AnalyzerRequest, runAnalyzers } from '../../execution/run-analyzers.mts';

it('runs the entry-point policy through the differential analyzer process', async () => {
  const analyzer = createEntryPointAnalyzer({
    version: 'fixture',
    configurationHash: 'fixture',
    exclusions: [],
    sourceRoots: ['src/main'],
    shardWeight: 1,
  });
  const temporaryRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-diff-'));
  const projectRoot = path.join(temporaryRoot, 'base');
  cpSync(
    path.join(PACKAGE_ROOT, 'languages/typescript/preset/entry-points/fixtures/signals'),
    projectRoot,
    {
      recursive: true,
    },
  );
  try {
    const request: AnalyzerRequest = {
      analyzers: [analyzer],
      projectRoot,
      policyRoot: PACKAGE_ROOT,
      toolRoot: PACKAGE_ROOT,
      liveProjectRoot: PACKAGE_ROOT,
      snapshot: 'head',
      baselineRoot: undefined,
      baselineMovesFile: undefined,
      headPolicyFile: undefined,
      mutationScope: undefined,
      logRoot: undefined,
      runTasks: undefined,
    };
    const run = await runAnalyzers(request);
    expect(run.toolErrors).toEqual([]);
    expect(run.reports.get(ANALYZER_NAME)?.findings).toHaveLength(3);
  } finally {
    rmSync(temporaryRoot, { recursive: true, force: true });
  }
});
