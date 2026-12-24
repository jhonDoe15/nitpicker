import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryProjectMaker } from '../../core/test-support/temporary-roots.mts';
import { recordDurations, type ReportedModule } from './record-durations.mts';

const project = temporaryProjectMaker('record-durations-');
const ROOT = path.resolve(import.meta.dirname, '../..');

function measured(file: string, duration: number): ReportedModule {
  const diagnostic = () => ({
    environmentSetupDuration: 0,
    prepareDuration: 0,
    collectDuration: 0,
    setupDuration: 0,
    duration,
  });
  return { moduleId: path.join(ROOT, file), diagnostic };
}

function profile(): string {
  return path.join(project({ 'durations.json': '{"a.test.mts": 4}' }), 'durations.json');
}

describe('recording test durations', () => {
  it('adds what the run measured to the profile', async () => {
    const file = profile();

    await recordDurations(['--shard=1/2'], file, async (_argv, reporter) => {
      reporter.onTestRunEnd([measured('b.test.mts', 2500)]);
      return Promise.resolve(true);
    });

    expect(JSON.parse(readFileSync(file, 'utf8'))).toEqual({ 'a.test.mts': 4, 'b.test.mts': 3 });
  });

  it('leaves the profile as it is when the run failed', async () => {
    const file = profile();
    writeFileSync(file, '{}');

    await recordDurations([], file, () => Promise.resolve(false));

    expect(readFileSync(file, 'utf8')).toBe('{}');
  });
});
