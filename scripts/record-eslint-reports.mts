import { spawnSync, type SpawnSyncOptions, type SpawnSyncReturns } from 'node:child_process';
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { type Fields, requiredFields } from './json/fields.mts';
import { containedPath } from '../core/fix/tool-steps/paths/contained-path.mts';
import { TOOL_RUN_CEILING_MS } from '../shared/processes/deadlines.mts';
import { installedVersions } from '../core/diff/tests/analysis/eslint/test-support/eslint-recording-key.mts';
import { whenInvoked } from '../shared/entry/when-invoked.mjs';

const toolRoot = path.resolve(import.meta.dirname, '..');
const outputPath = path.join(toolRoot, 'core/diff/fixtures/eslint-recorded-reports.json');

function recordedSnapshots(recordDirectory: string): Fields[] {
  const snapshots = new Map<string, Fields>();
  for (const entry of readdirSync(recordDirectory)) {
    const parsed: unknown = JSON.parse(readFileSync(containedPath(recordDirectory, entry), 'utf8'));
    const record = requiredFields(parsed, entry);
    snapshots.set(JSON.stringify([record['policySha'], record['files']]), record);
  }
  return [...snapshots.values()].sort((left, right) =>
    JSON.stringify([left['policyConfig'], left['files'], left['policySha']]).localeCompare(
      JSON.stringify([right['policyConfig'], right['files'], right['policySha']]),
    ),
  );
}

type Recording = {
  readonly run: (
    command: string,
    args: readonly string[],
    options: SpawnSyncOptions,
  ) => Pick<SpawnSyncReturns<unknown>, 'status'>;
  readonly output: string;
};

export function recordEslintReports(
  environment: NodeJS.ProcessEnv,
  { run: spawn, output }: Recording,
): number {
  const recordDirectory = mkdtempSync(path.join(tmpdir(), 'eslint-records-'));
  try {
    const run = spawn(
      process.execPath,
      [
        path.join(toolRoot, 'node_modules/vitest/vitest.mjs'),
        'run',
        '--config',
        'vitest.config.mts',
        'core/diff/tests/analysis/eslint/',
        '--testTimeout=300000',
      ],
      {
        cwd: toolRoot,
        env: { ...environment, NITPICKER_DIFF_RECORD_DIR: recordDirectory },
        stdio: 'inherit',
        timeout: TOOL_RUN_CEILING_MS,
      },
    );
    if (run.status !== 0) {
      throw new Error(`recording run failed with exit status ${String(run.status)}`);
    }
    const sorted = recordedSnapshots(recordDirectory);
    writeFileSync(
      output,
      `${JSON.stringify({ versions: installedVersions(), snapshots: sorted }, null, 2)}\n`,
    );
    const format = spawn(
      process.execPath,
      [path.join(toolRoot, 'node_modules/prettier/bin/prettier.cjs'), '--write', output],
      { cwd: toolRoot, stdio: 'inherit', timeout: TOOL_RUN_CEILING_MS },
    );
    if (format.status !== 0) {
      throw new Error(`prettier failed with exit status ${String(format.status)}`);
    }
    return sorted.length;
  } finally {
    rmSync(recordDirectory, { recursive: true, force: true });
  }
}

whenInvoked(import.meta.url, () => {
  const recorded = recordEslintReports(process.env, { run: spawnSync, output: outputPath });
  process.stdout.write(`Recorded ${String(recorded)} snapshots to ${outputPath}\n`);
});
