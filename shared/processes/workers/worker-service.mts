import { MessagePort, parentPort, workerData } from 'node:worker_threads';
import { fieldOf, messageOf } from '../../values/readers.mts';
import { signalFrom, WORKER_DIED, WORKER_READY } from './worker-bridge.mts';

type Service<Request> = {
  readonly answer: (request: Request) => Promise<object>;
  readonly end?: () => void;
  readonly errors: { readonly write: (text: string) => unknown };
};
type Channel = {
  readonly parent: MessagePort;
  readonly replies: MessagePort;
  readonly signal: Int32Array;
};
type Message<Request> = (Request & { readonly id: number }) | { readonly stop: true };

function openChannel(): Channel | undefined {
  const signal: unknown = fieldOf(workerData, 'signal');
  const replies: unknown = fieldOf(workerData, 'replies');
  return parentPort !== null && signal instanceof Int32Array && replies instanceof MessagePort
    ? { parent: parentPort, replies, signal }
    : undefined;
}

export function serveBridge<Request>({ answer, end, errors }: Service<Request>): void {
  const channel = openChannel();
  if (channel === undefined) {
    return;
  }
  const { parent, replies, signal } = channel;
  let isServing = true;

  function died(): void {
    isServing = false;
    end?.();
    signalFrom(signal, WORKER_DIED);
  }

  async function serve(request: Request & { readonly id: number }): Promise<void> {
    try {
      const reply = await answer(request);
      if (isServing) {
        replies.postMessage({ id: request.id, reply });
        signalFrom(signal, request.id);
      }
    } catch (error) {
      errors.write(`the worker cannot answer: ${messageOf(error)}\n`);
      died();
    }
  }

  process.on('uncaughtException', died);
  process.on('unhandledRejection', died);
  process.on('exit', died);
  parent.on('message', (message: Message<Request>) => {
    if ('stop' in message) {
      end?.();
      parent.close();
      replies.close();
      return;
    }
    if (isServing) {
      void serve(message);
    }
  });
  signalFrom(signal, WORKER_READY);
}
