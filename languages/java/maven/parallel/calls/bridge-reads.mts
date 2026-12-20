import { type MessagePort, receiveMessageOnPort } from 'node:worker_threads';

export function messagesOn(port: MessagePort): Iterable<unknown> {
  return {
    [Symbol.iterator]: () => ({
      next(): IteratorResult<unknown> {
        const received = receiveMessageOnPort(port);
        return received === undefined
          ? { done: true, value: undefined }
          : { done: false, value: received.message };
      },
    }),
  };
}

export function remainingMs(giveUp: number): Iterable<number> {
  return {
    [Symbol.iterator]: () => ({
      next(): IteratorResult<number> {
        const left = giveUp - Date.now();
        return left > 0 ? { done: false, value: left } : { done: true, value: undefined };
      },
    }),
  };
}
