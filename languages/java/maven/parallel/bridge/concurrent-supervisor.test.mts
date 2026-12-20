import { spawnSync, type SpawnSyncReturns } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { temporaryTrees } from '../../../test-support/temporary-trees.mts';
import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import { callUntyped } from '../../../adapters/typed/java-values.mts';
import { rerunUnserved, runToolsConcurrently } from '../concurrent-tools.mts';
import { stopToolCalls } from '../calls/tool-calls.mts';

vi.mock('node:child_process', async (importOriginal) => {
  const original = await importOriginal<typeof import('node:child_process')>();
  return { ...original, spawnSync: vi.fn(original.spawnSync) };
});

const TOOLS_URL = checkoutModuleUrl(
  new URL('../test-support/marker-tools.mjs', import.meta.url),
).href;
const CALLS_OFF = 'NITPICKER_NODE_CALLS_OFF';
const SUPERVISOR_FAILED = 'The Java tool supervisor failed: boom';
const trees = temporaryTrees('nitpicker-concurrent-supervisor-');

afterEach(() => {
  stopToolCalls();
  trees.cleanup();
  vi.unstubAllEnvs();
});

function markerTask(file: string) {
  return {
    run: () => undefined,
    url: TOOLS_URL,
    name: 'writeMarker',
    options: { file, text: 'ran' },
  };
}

function supervisorReply(fields: Partial<SpawnSyncReturns<string>>): SpawnSyncReturns<string> {
  return { pid: 0, output: [], stdout: '', stderr: '', status: 0, signal: null, ...fields };
}

describe('runToolsConcurrently in a supervisor process', () => {
  it('runs the tools in one supervisor process when the long-lived calls are off', () => {
    vi.stubEnv(CALLS_OFF, '1');
    const file = path.join(trees.tree(), 'marker');

    callUntyped(runToolsConcurrently, [markerTask(file)], {});

    expect(readFileSync(file, 'utf8')).toBe('ran');
  });

  it('throws the error of a supervisor that could not start', () => {
    vi.stubEnv(CALLS_OFF, '1');
    vi.mocked(spawnSync).mockReturnValueOnce(supervisorReply({ error: new Error('no node') }));

    expect(() => {
      callUntyped(runToolsConcurrently, [markerTask('unused')], {});
    }).toThrow(new Error('no node'));
  });

  it('throws what a failed supervisor wrote', () => {
    vi.stubEnv(CALLS_OFF, '1');
    vi.mocked(spawnSync).mockReturnValueOnce(supervisorReply({ status: 2, stderr: ' boom \n' }));

    expect(() => {
      callUntyped(runToolsConcurrently, [markerTask('unused')], {});
    }).toThrow(new Error(SUPERVISOR_FAILED));
  });

  it('falls back to the supervisor when the long-lived calls fail', () => {
    let reads = 0;
    const failingOnce = {
      toJSON() {
        reads += 1;
        if (reads === 1) {
          throw new Error('not serialisable once');
        }
        return {};
      },
    };
    const task = { ...markerTask('unused'), options: failingOnce };
    vi.mocked(spawnSync).mockReturnValueOnce(supervisorReply({ stdout: '[{}]' }));

    callUntyped(runToolsConcurrently, [task], {});

    expect(reads).toBe(2);
  });

  it('reruns only the tools no call server served and keeps the other outcomes', () => {
    const tasks = ['a', 'b', 'c'].map((name) => markerTask(name));
    const served = [{ unserved: true }, { done: 'b' }, { unserved: true }];
    const rerunner = vi.fn(() => [{ done: 'a' }, { done: 'c' }]);

    const merged = rerunUnserved(tasks, served, rerunner);

    expect(merged).toEqual([{ done: 'a' }, { done: 'b' }, { done: 'c' }]);
    expect(rerunner).toHaveBeenCalledWith([tasks[0], tasks[2]]);
  });

  it('reruns nothing when every tool was served', () => {
    const rerunner = vi.fn(() => []);
    const served = [{}];

    expect(rerunUnserved([markerTask('a')], served, rerunner)).toBe(served);
    expect(rerunner).toHaveBeenCalledTimes(0);
  });
});
