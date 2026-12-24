import { type MessagePort, parentPort, workerData } from 'node:worker_threads';
import { signalFrom, WORKER_DIED, WORKER_READY } from '../worker-bridge.mts';

type Probe = {
  readonly id: number;
  readonly mode: 'echo' | 'silent' | 'die' | 'exit' | 'other-id-first';
  readonly variable?: string;
};
type Channels = { readonly signal: Int32Array; readonly replies: MessagePort };

const { signal, replies }: Channels = workerData;
const served = { count: 0 };

parentPort?.on('message', ({ id, mode, variable = '' }: Probe) => {
  if (mode === 'silent') {
    return;
  }
  if (mode === 'exit') {
    process.exit(1);
  }
  if (mode === 'die') {
    signalFrom(signal, WORKER_DIED);
    return;
  }
  if (mode === 'other-id-first') {
    replies.postMessage({ id: id + 1, count: -1 });
  }
  served.count += 1;
  replies.postMessage({ id, count: served.count, variable: process.env[variable] });
  signalFrom(signal, id);
});
process.on('exit', () => {
  signalFrom(signal, WORKER_DIED);
});
signalFrom(signal, WORKER_READY);
