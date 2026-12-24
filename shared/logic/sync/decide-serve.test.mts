import { MessageChannel } from 'node:worker_threads';
import { describe, expect, it } from 'vitest';
import { binary, name, number } from '../test-support/build.mts';
import { startDecisionWorker } from './decide-serve.mts';
import { answerCache } from './decide-sync.mts';

const x = name('x');
const refused = binary('>', x, number('20'));
const QUESTIONS = 4;
const REFUSAL = 'decide-worker runs only as the solver worker that decideSync starts';

describe('startDecisionWorker', () => {
  it('answers each question in turn, then closes when told to stop', async () => {
    const questions = new MessageChannel();
    const replies = new MessageChannel();
    const signal = new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT));
    const closed = new Promise((resolve) => questions.port2.once('close', resolve));
    const answers = new Promise<unknown[]>((resolve) => {
      const found: unknown[] = [];
      replies.port2.on('message', (message: unknown) => {
        found.push(message);
        if (found.length === QUESTIONS) {
          resolve(found);
        }
      });
    });
    startDecisionWorker(questions.port2, { signal, replies: replies.port1 });
    const ask = (id: number, explain: boolean, conditions: unknown) => {
      questions.port1.postMessage({
        id,
        explain,
        conditions,
        query: refused,
        options: { integers: true },
      });
    };
    ask(1, false, []);
    ask(2, true, []);
    ask(3, true, [refused]);
    ask(4, false, 'not a list');
    const received = await answers;
    questions.port1.postMessage({ stop: true });
    await closed;
    replies.port1.close();

    const failure: unknown = expect.any(String);

    expect(received).toEqual([
      { id: 1, result: 'open' },
      { id: 2, result: 'name:"x" = 20' },
      { id: 3, result: 'none' },
      { id: 4, result: 'open', failure },
    ]);
  });

  it.each([
    ['no parent port', false, {}],
    ['no channels', true, undefined],
    ['a signal that is no shared array', true, { signal: 0, replies: undefined }],
    ['no replies port', true, { signal: new Int32Array(1), replies: 0 }],
  ])('refuses to run with %s', (_case, hasPort, channels) => {
    const { port1 } = new MessageChannel();

    expect(() => {
      startDecisionWorker(hasPort ? port1 : undefined, channels);
    }).toThrow(new Error(REFUSAL));
    port1.close();
  });
});

describe('answerCache', () => {
  it('keeps no more answers than its limit', () => {
    const cache = answerCache(1);
    cache.keep('first', 'true');
    cache.keep('second', 'false');

    expect([cache.find('first'), cache.find('second')]).toEqual(['true', undefined]);
  });
});
