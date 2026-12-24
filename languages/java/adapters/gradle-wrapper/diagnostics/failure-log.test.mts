import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import {
  TROUBLESHOOTING_ANCHORS,
  troubleshootingLinkOf,
  withTroubleshooting,
  withoutTroubleshooting,
} from '../../../../../shared/messages/troubleshooting.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { gradleLog, withGradleLog } from './failure-log.mts';

const FAILED = 'Gradle failed';

vi.mock('node:fs', async (importOriginal) => ({
  ...(await importOriginal<typeof import('node:fs')>()),
  mkdirSync: vi.fn(),
  writeFileSync: vi.fn(),
}));

const LOG = { file: '/out/logs/java-head-gradle.log', label: 'out/logs/java-head-gradle.log' };

describe('withGradleLog', () => {
  it('saves the output under the report folder and names it after the message', () => {
    const error = withGradleLog(new Error(FAILED), { stdout: 'out', stderr: 'err' }, LOG);

    expect(error.message).toBe('Gradle failed\nFull Gradle log: out/logs/java-head-gradle.log');
    expect(vi.mocked(mkdirSync)).toHaveBeenCalledWith('/out/logs', { recursive: true });
    expect(vi.mocked(writeFileSync)).toHaveBeenCalledWith(
      LOG.file,
      '=== stdout ===\nout\n=== stderr ===\nerr',
      { mode: 0o600 },
    );
  });

  it('leaves the error alone and writes nothing without a report folder', () => {
    const buildError = new Error(FAILED);
    vi.mocked(writeFileSync).mockClear();

    expect(withGradleLog(buildError, { stdout: '', stderr: '' }, gradleLog({}))).toBe(buildError);
    expect(vi.mocked(writeFileSync)).not.toHaveBeenCalled();
  });

  it('reports the storage problem alongside the original build error', () => {
    const buildError = new Error('Gradle test task failed');
    const storageError = new Error('disk is full');
    vi.mocked(writeFileSync).mockImplementation(() => {
      throw storageError;
    });

    const error = withGradleLog(buildError, { stdout: '', stderr: 'test failed' }, LOG);

    expect(error.message).toBe(
      'Gradle test task failed\nCould not save the Gradle log: disk is full',
    );
    expect(error.cause).toBe(storageError);
    expect(fieldOf(error, 'errors')).toEqual([buildError, storageError]);
  });
});

describe('a Gradle log beside an explained failure', () => {
  it('goes before the troubleshooting link of the message', () => {
    vi.mocked(writeFileSync).mockImplementation(() => undefined);
    const explained = withTroubleshooting(FAILED, TROUBLESHOOTING_ANCHORS.gradleFails);
    const link = troubleshootingLinkOf(explained);

    const error = withGradleLog(new Error(explained), {}, LOG);

    expect(error.message.split('\n')).toEqual([
      withoutTroubleshooting(explained),
      'Full Gradle log: out/logs/java-head-gradle.log',
      link,
    ]);
  });

  it('is shown by its path when no label names the report folder', () => {
    const file = path.join('/p/logs', 'java-head-gradle.log');

    expect(gradleLog({ logRoot: '/p/logs' })).toEqual({ file, label: file });
  });
});

describe('gradleLog', () => {
  it('names the log after the preset and the snapshot, shown by its label', () => {
    expect(
      gradleLog({
        logRoot: '/p/reports/logs',
        logLabel: 'reports/logs',
        preset: 'kotlin',
        snapshot: 'base',
      }),
    ).toEqual({
      file: '/p/reports/logs/kotlin-base-gradle.log',
      label: 'reports/logs/kotlin-base-gradle.log',
    });
  });
});
