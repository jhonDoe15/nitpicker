import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { libcOfProcess } from '../../../../../../core/tooling/native-binary/libc/libc.mts';
import type { SideLane, SpawnCall } from '../../typed/process-types.mts';
import { sendableResult } from './lane-result.mts';
import { openSideLane, sideLaneFor } from './side-lane.mts';

const LONG_MS = 60_000;
const SHORT_MS = 200;
const lanes: SideLane[] = [];
const folders: string[] = [];

function folder(): string {
  const made = mkdtempSync(path.join(tmpdir(), 'nitpicker-side-lane-'));
  folders.push(made);
  return made;
}

function opened(...script: Parameters<typeof openSideLane>): SideLane {
  const lane = openSideLane(...script);
  lanes.push(lane);
  return lane;
}

function call(code: string, options: Partial<SpawnCall['options']> = {}): SpawnCall {
  return {
    command: process.execPath,
    args: ['-e', code],
    options: { encoding: 'utf8', timeout: LONG_MS, ...options },
  };
}

afterEach(() => {
  for (const lane of lanes.splice(0)) lane.stop();
  for (const made of folders.splice(0)) rmSync(made, { recursive: true, force: true });
  vi.restoreAllMocks();
});

describe('the side lane', () => {
  it('runs a command while the caller is busy, before the caller asks for its result', () => {
    const file = path.join(folder(), 'started');
    const settle = opened().begin(call(`fs.writeFileSync(${JSON.stringify(file)}, '')`));
    const waiting = `setInterval(() => fs.existsSync(${JSON.stringify(file)}) && process.exit(), 10)`;

    expect(sendableResult(call(waiting)).status).toBe(0);
    expect(settle()?.status).toBe(0);
  });

  it('does not hold back the look-up of the C library while a command runs', () => {
    const settle = opened().begin(call('setTimeout(() => {}, 1000)'));
    const report = vi.spyOn(process.report, 'getReport');
    libcOfProcess();

    expect(report).not.toHaveBeenCalled();
    expect(settle()?.status).toBe(0);
  });

  it('says that a command timed out when no answer comes, and does not run it again', () => {
    vi.spyOn(Date, 'now').mockReturnValueOnce(0).mockReturnValueOnce(0);
    const settle = opened().begin(call('setTimeout(() => {}, 1000)'));

    expect(settle()?.error?.code).toBe('ETIMEDOUT');
  });

  it('gives each of two waiting commands its own result, one after the other', () => {
    const lane = opened();
    const first = lane.begin(call('console.log("first"); process.exitCode = 3'));
    const second = lane.begin(call('console.error("second")'));

    expect(first()).toEqual({ status: 3, stdout: 'first\n', stderr: '' });
    expect(second()).toEqual({ status: 0, stdout: '', stderr: 'second\n' });
  });

  it.each([
    ['is missing', { ...call(''), command: 'no-such-nitpicker-tool' }, 'ENOENT'],
    ['runs too long', call('setTimeout(() => {}, 30000)', { timeout: SHORT_MS }), 'ETIMEDOUT'],
    ['prints too much', call('console.log("x".repeat(99))', { maxBuffer: 9 }), 'ENOBUFS'],
  ])('says so when a command %s, as a plain run does', (_, failing, code) => {
    const result = opened().begin(failing)();

    expect(result?.error?.code).toBe(code);
    expect(result).toEqual(sendableResult(failing));
  });

  it('has no result when its worker cannot start or was stopped', () => {
    const lane = opened();
    const settle = lane.begin(call(''));
    lane.stop();

    expect(settle()).toBeUndefined();
    expect(opened(new URL('https://localhost/worker.mjs')).begin(call(''))()).toBeUndefined();
  });

  it.each([
    ['only one process may run', undefined, '1', false],
    ['more processes may run', undefined, '2', true],
    ['the limit is not a number', undefined, 'x', false],
    ['the caller spawns in its own way', () => undefined, '2', false],
  ])('is opened or left out when %s', (_, spawn, limit, isOpen) => {
    const lane = sideLaneFor({ spawn }, { NITPICKER_MAX_PARALLEL: limit });

    expect(lane !== undefined).toBe(isOpen);
  });
});
