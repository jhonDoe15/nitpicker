import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { leanRerun, leanRerunNotes } from './lean-rerun.mts';

const KILLED =
  'Gradle build daemon disappeared unexpectedly (it may have been killed or may have crashed)';

const run = {
  args: ['--quiet', '--max-workers=4', '-Pnitpicker.node=/bin/node', 'check'],
  environment: { PATH: '/bin', NITPICKER_ENGINE_SESSIONS: '/a', NITPICKER_TOOL_HOSTS: '/b' },
};

const folders: string[] = [];

afterEach(() => {
  for (const folder of folders.splice(0)) {
    rmSync(folder, { recursive: true, force: true });
  }
});

function noted(): { reportBase: string; warn: { write: () => boolean } } {
  const reportBase = mkdtempSync(path.join(tmpdir(), 'nitpicker-lean-rerun-'));
  folders.push(reportBase);
  return { reportBase, warn: { write: vi.fn<() => boolean>() } };
}

describe('leanRerun', () => {
  it('runs a build that ran out of memory again with one worker and nothing kept alive', () => {
    const to = noted();

    expect(leanRerunNotes(to.reportBase)).toEqual([]);
    expect(leanRerun(run, KILLED, to)).toEqual({
      args: ['--quiet', '-Pnitpicker.node=/bin/node', 'check', '--max-workers=1'],
      environment: {
        PATH: '/bin',
        NITPICKER_NO_ENGINE_SESSIONS: '1',
        NITPICKER_NO_TOOL_HOSTS: '1',
      },
    });
    expect(to.warn.write).toHaveBeenCalledOnce();
    expect(leanRerunNotes(to.reportBase)).toHaveLength(1);
  });

  it('leaves a build that failed for another reason, or was already run this way, alone', () => {
    const to = noted();
    const lean = leanRerun(run, 'java.lang.OutOfMemoryError: Java heap space', to);

    expect(leanRerun(run, 'error: cannot find symbol', to)).toBeUndefined();
    expect(lean && leanRerun(lean, KILLED, to)).toBeUndefined();
    expect(to.warn.write).toHaveBeenCalledOnce();
  });
});
