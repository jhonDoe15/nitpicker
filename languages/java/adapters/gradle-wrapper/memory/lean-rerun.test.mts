import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { leanRerun, leanRerunNotes } from './lean-rerun.mts';

const KILLED =
  'Gradle build daemon disappeared unexpectedly (it may have been killed or may have crashed)';

const run = {
  args: ['--quiet', '--max-workers=4', '-Pnitpicker.node=/bin/node', 'check'],
  environment: { PATH: '/bin', NITPICKER_ENGINE_SESSIONS: '/a' },
};

const folders: string[] = [];

afterEach(() => {
  for (const folder of folders.splice(0)) {
    rmSync(folder, { recursive: true, force: true });
  }
});

function noted(): { reportBase: string; budget: object; warn: { write: () => boolean } } {
  const reportBase = mkdtempSync(path.join(tmpdir(), 'nitpicker-lean-rerun-'));
  folders.push(reportBase);
  return { reportBase, budget: {}, warn: { write: vi.fn<() => boolean>() } };
}

describe('leanRerun', () => {
  it('runs a build that ran out of memory again with one worker and nothing kept alive', () => {
    const to = noted();

    expect(leanRerunNotes(to.reportBase)).toEqual([]);
    expect(leanRerun(run, KILLED, to)).toEqual({
      args: ['--quiet', '-Pnitpicker.node=/bin/node', 'check', '--max-workers=1'],
      environment: { PATH: '/bin', NITPICKER_NO_ENGINE_SESSIONS: '1' },
    });
    expect(to.warn.write).toHaveBeenCalledOnce();
    expect(leanRerunNotes(to.reportBase)).toHaveLength(1);
  });

  it('runs again for a tool JVM the system killed', () => {
    const output = "Process 'command '/jdk/bin/java'' finished with non-zero exit value 137";

    expect(leanRerun(run, output, noted())?.args).toContain('--max-workers=1');
  });

  it('leaves a build alone that lost no process, whatever its sources or tests say of memory', () => {
    const to = noted();

    expect(leanRerun(run, 'error: cannot find symbol', to)).toBeUndefined();
    expect(leanRerun(run, 'java.lang.OutOfMemoryError: Java heap space', to)).toBeUndefined();
    expect(to.warn.write).not.toHaveBeenCalled();
  });
});
