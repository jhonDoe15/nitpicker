import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../shared/test-support/scratch-trees.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { exists, isZombie, pollUntil, readReply, requestId } from './worker-files.mts';

const scratchTree = scratchTrees('nitpicker-worker-files-');

const MISSING_PID = 2 ** 30;

async function rejectionOf(promise: Promise<unknown>): Promise<unknown> {
  try {
    await promise;
    return undefined;
  } catch (error) {
    return error;
  }
}

describe('worker files', () => {
  it('names requests by their file and nothing else', () => {
    expect([requestId('12-34.request.json'), requestId('worker.json')]).toEqual([
      '12-34',
      undefined,
    ]);
  });
  it('reads a reply, and a malformed one as a crash with no output', () => {
    const root = scratchTree({});
    const good = path.join(root, 'good.json');
    const bad = path.join(root, 'bad.json');
    writeFileSync(good, JSON.stringify({ status: 1, stdout: '[]', stderr: 'warn' }));
    writeFileSync(bad, JSON.stringify({ status: 'one', stdout: 3 }));

    expect([readReply(good), readReply(bad)]).toEqual([
      { status: 1, stdout: '[]', stderr: 'warn' },
      { status: 2, stdout: '', stderr: '' },
    ]);
  });
  it('sees no zombie in a running process or one that is gone', () => {
    expect([isZombie(process.pid), isZombie(MISSING_PID)]).toEqual([false, false]);
  });
  it('tells a missing file from a path it cannot check', async () => {
    const root = scratchTree({ 'file.txt': '' });
    const file = path.join(root, 'file.txt');
    const inside = path.join(file, 'inside');

    expect([await exists(file), await exists(path.join(root, 'missing'))]).toEqual([true, false]);
    const failure = await rejectionOf(exists(inside));
    expect([fieldOf(failure, 'code'), fieldOf(failure, 'path')]).toEqual(['ENOTDIR', inside]);
  });
});

describe('pollUntil', () => {
  it('checks again until the check gives a value', async () => {
    const answers = [undefined, undefined, 'done'];

    expect(await pollUntil(() => Promise.resolve(answers.shift()))).toBe('done');
    expect(answers).toEqual([]);
  });
  it('rejects with the error a check throws, wrapping a thrown value that is not an error', async () => {
    const error = new Error('failed');
    const caught = await rejectionOf(
      pollUntil(() => {
        throw error;
      }),
    );
    const wrapped = await rejectionOf(
      pollUntil(() => {
        AbortSignal.abort('text').throwIfAborted();
        return Promise.resolve(undefined);
      }),
    );

    expect(caught).toBe(error);
    expect([fieldOf(wrapped, 'message'), fieldOf(wrapped, 'cause')]).toEqual(['text', 'text']);
  });
});
