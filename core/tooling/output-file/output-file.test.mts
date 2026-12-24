import { execFileSync, spawnSync, type SpawnSyncOptions } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import {
  openOutputFile as untypedOpenOutputFile,
  spawnSyncWithOutputFile as untypedSpawnSyncWithOutputFile,
} from './output-file.mts';
import { removeTrackedTemporaryPaths } from '../temporary-files.mts';
import { environmentWithoutGit } from '../../../shared/test-support/environment/git-free-environment.mts';

type Collected = {
  error?: Error & {
    code?: string;
    syscall?: string;
    path?: string;
    spawnargs?: string[];
    errno?: number;
  };
  status: number | null;
  stdout: string | Buffer;
  stderr: string | Buffer;
  output: unknown[];
};
type OutputFile = {
  directory: string;
  descriptor: number;
  size: () => number;
  read: (encoding: BufferEncoding | null) => string | Buffer;
  remove: () => void;
};

const spawnSyncWithOutputFile: (
  command: string,
  args: string[],
  options?: SpawnSyncOptions,
) => Collected = untypedSpawnSyncWithOutputFile;
const openOutputFile: () => OutputFile = untypedOpenOutputFile;

const REPORT_BYTES = 3 * 1024 * 1024;
const GIT_TIMEOUT_MS = 30_000;
const LARGE_BUFFER = 16 * 1024 * 1024;
const GIT_ENVIRONMENT = {
  ...environmentWithoutGit(),
  GIT_CONFIG_GLOBAL: '/dev/null',
  GIT_CONFIG_NOSYSTEM: '1',
};

describe('reading a child report through a file instead of a pipe', () => {
  const report = `${JSON.stringify({ findings: 'x'.repeat(REPORT_BYTES) })}\n`;
  let repository: string;
  let blob: string;

  function catBlob(options?: SpawnSyncOptions) {
    return spawnSyncWithOutputFile('git', ['cat-file', 'blob', blob], {
      cwd: repository,
      env: GIT_ENVIRONMENT,
      ...options,
    });
  }

  beforeAll(() => {
    repository = mkdtempSync(path.join(tmpdir(), 'nitpicker-output-file-test-'));
    execFileSync('git', ['init', '-q'], {
      cwd: repository,
      env: GIT_ENVIRONMENT,
      timeout: GIT_TIMEOUT_MS,
    });
    writeFileSync(path.join(repository, 'report.json'), report);
    blob = execFileSync('git', ['hash-object', '-w', 'report.json'], {
      cwd: repository,
      env: GIT_ENVIRONMENT,
      encoding: 'utf8',
      timeout: GIT_TIMEOUT_MS,
    }).trim();
  });

  afterAll(() => {
    rmSync(repository, { recursive: true, force: true });
  });

  it('returns the whole stdout of a multi-megabyte report as spawnSync would', () => {
    const result = catBlob({ encoding: 'utf8', maxBuffer: LARGE_BUFFER });

    expect(result.error).toBeUndefined();
    expect(result.status).toBe(0);
    expect(result.stdout).toBe(report);
    expect(result.stderr).toBe('');
    expect(result.output).toEqual([null, report, '']);
  });

  it('returns a Buffer without an encoding', () => {
    const result = catBlob({ maxBuffer: LARGE_BUFFER });

    expect(Buffer.isBuffer(result.stdout)).toBe(true);
    expect(result.stdout.length).toBe(Buffer.byteLength(report));
  });

  it('reports ENOBUFS with the stdout cut at maxBuffer, as spawnSync does', () => {
    const result = catBlob({ encoding: 'utf8', maxBuffer: 1024 });

    const { code, syscall, path: command, spawnargs } = result.error ?? {};

    expect([code, syscall, command, spawnargs]).toEqual([
      'ENOBUFS',
      'spawnSync git',
      'git',
      ['cat-file', 'blob', blob],
    ]);
    expect(result.error?.errno).toBeLessThan(0);
    expect(result.stdout).toBe(report.slice(0, 1024));
  });

  it('applies the 1 MiB maxBuffer of spawnSync when none is given', () => {
    const result = catBlob({ encoding: 'utf8' });

    expect(result.error?.code).toBe('ENOBUFS');
    expect(result.stdout.length).toBe(1024 * 1024);
  });

  it('returns the spawnSync result unchanged when the command cannot start', () => {
    const missing = 'nitpicker-missing-command';
    const native = spawnSync(missing, [], { encoding: 'utf8', timeout: GIT_TIMEOUT_MS });
    const result = spawnSyncWithOutputFile(missing, [], {
      encoding: 'utf8',
      timeout: GIT_TIMEOUT_MS,
    });

    expect(result.error?.code).toBe('ENOENT');
    expect([result.stdout, result.output]).toEqual([native.stdout, native.output]);
  });

  it('keeps the other streams, so input still reaches the child', () => {
    const result = spawnSyncWithOutputFile('git', ['hash-object', '--stdin'], {
      cwd: repository,
      env: GIT_ENVIRONMENT,
      input: report,
      encoding: 'utf8',
      stdio: ['pipe', 'pipe', 'pipe'],
    });

    expect(result.stdout.toString().trim()).toBe(blob);
  });

  it('removes the temporary directory once it is read', () => {
    const file = openOutputFile();
    writeFileSync(file.descriptor, 'written');

    expect(file.read('utf8')).toBe('written');
    expect(file.size()).toBe('written'.length);
    file.remove();
    expect(existsSync(file.directory)).toBe(false);
  });

  it('leaves no directory behind when the process ends before the file is removed', () => {
    const file = openOutputFile();

    removeTrackedTemporaryPaths();

    expect(existsSync(file.directory)).toBe(false);
    file.remove();
  });

  it('reads text without an encoding name and tolerates a second remove', () => {
    const file = openOutputFile();
    writeFileSync(file.descriptor, 'written');

    expect(file.read(null)).toBe('written');
    file.remove();
    file.remove();
    expect(existsSync(file.directory)).toBe(false);
  });

  it('keeps the directory until it is removed on Windows', () => {
    const platform = vi.spyOn(process, 'platform', 'get').mockReturnValue('win32');
    const file = openOutputFile();
    platform.mockRestore();

    expect(existsSync(file.directory)).toBe(true);
    file.remove();
    expect(existsSync(file.directory)).toBe(false);
  });
});
