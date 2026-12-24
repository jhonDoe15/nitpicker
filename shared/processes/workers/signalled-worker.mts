import { MessageChannel, type MessagePort, Worker, type WorkerOptions } from 'node:worker_threads';

export type SignalledWorker = { readonly worker: Worker; readonly replies: MessagePort };

export function signalledWorker(
  script: URL,
  signal: Int32Array,
  env?: WorkerOptions['env'],
): SignalledWorker {
  const { port1, port2 } = new MessageChannel();
  const worker = new Worker(script, {
    workerData: { signal, replies: port2 },
    transferList: [port2],
    ...(env === undefined ? {} : { env }),
  });
  worker.unref();
  port1.unref();
  return { worker, replies: port1 };
}
