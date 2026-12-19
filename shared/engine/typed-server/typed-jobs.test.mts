import { describe, expect, it } from 'vitest';
import { Socket } from 'node:net';
import { type Job, numbered, takeLiveJob, withLiveJob } from './typed-jobs.mts';

describe('numbered', () => {
  it('puts the job number first in the JSON object', () => {
    expect(numbered('{"args":["a"]}', 7)).toBe('{"id":7,"args":["a"]}');
    expect(numbered(' { "args": [] } ', 1)).toBe('{"id":1,"args": [] }');
    expect(numbered('{}', 2)).toBe('{"id":2}');
    expect(JSON.parse(numbered('{ }', 3) ?? '')).toEqual({ id: 3 });
  });

  it('refuses a line that is not a JSON object', () => {
    expect(numbered('[1]', 1)).toBeUndefined();
    expect(numbered('', 1)).toBeUndefined();
  });
});

describe('takeLiveJob', () => {
  const jobOf = (destroyed: boolean, line: string): Job => {
    const socket = new Socket();
    if (destroyed) {
      socket.destroy();
    }
    return { socket, line };
  };

  it('takes the first job whose caller is still there and keeps the ones behind it', () => {
    const state = { queue: [jobOf(true, 'gone'), jobOf(false, 'a'), jobOf(false, 'b')] };
    expect(takeLiveJob(state)?.line).toBe('a');
    expect(state.queue.map(({ line }) => line)).toEqual(['b']);
  });

  it('empties the queue when every caller went away', () => {
    const state = { queue: [jobOf(true, 'gone'), jobOf(true, 'also gone')] };
    expect(takeLiveJob(state)).toBeUndefined();
    expect(state.queue).toEqual([]);
  });
});

describe('withLiveJob', () => {
  it('hands over the first live job, and nothing when there is none', () => {
    const live = { socket: new Socket(), line: 'a' };
    const state = { queue: [live] };
    const lines: string[] = [];
    withLiveJob(state, ({ line }) => lines.push(line));
    withLiveJob(state, ({ line }) => lines.push(line));
    expect(lines).toEqual(['a']);
    expect(state.queue).toEqual([]);
  });
});
