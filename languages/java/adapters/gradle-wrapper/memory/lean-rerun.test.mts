import { describe, expect, it, vi } from 'vitest';
import { leanRerun } from './lean-rerun.mts';

const KILLED =
  'Gradle build daemon disappeared unexpectedly (it may have been killed or may have crashed)';

const run = {
  args: ['--quiet', '--max-workers=4', '-Pnitpicker.node=/bin/node', 'check'],
  environment: { PATH: '/bin', NITPICKER_ENGINE_SESSIONS: '/a', NITPICKER_TOOL_HOSTS: '/b' },
};

describe('leanRerun', () => {
  it('runs a build that ran out of memory again with one worker and nothing kept alive', () => {
    const warn = { write: vi.fn<() => boolean>() };

    expect(leanRerun(run, KILLED, warn)).toEqual({
      args: ['--quiet', '-Pnitpicker.node=/bin/node', 'check', '--max-workers=1'],
      environment: {
        PATH: '/bin',
        NITPICKER_NO_ENGINE_SESSIONS: '1',
        NITPICKER_NO_TOOL_HOSTS: '1',
      },
    });
    expect(warn.write).toHaveBeenCalledOnce();
  });

  it('leaves a build that failed for another reason, or was already run this way, alone', () => {
    const warn = { write: vi.fn<() => boolean>() };
    const lean = leanRerun(run, 'java.lang.OutOfMemoryError: Java heap space', warn);

    expect(leanRerun(run, 'error: cannot find symbol', warn)).toBeUndefined();
    expect(lean && leanRerun(lean, KILLED, warn)).toBeUndefined();
    expect(warn.write).toHaveBeenCalledOnce();
  });
});
