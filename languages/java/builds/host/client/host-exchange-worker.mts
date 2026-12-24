import { MessagePort, parentPort, workerData } from 'node:worker_threads';
import {
  signalFrom,
  WORKER_DIED,
  WORKER_READY,
} from '../../../../../shared/processes/workers/worker-bridge.mts';
import { fieldOf, messageOf } from '../../../../../shared/values/readers.mts';
import { exchange, type Job, type Outcome } from './host-connect.mts';

export type ExchangeJob = Omit<Job, 'endsAt'>;
type ExchangeRequest = { readonly id: number; readonly job: ExchangeJob };

async function outcomeOf(job: ExchangeJob): Promise<Outcome> {
  try {
    return await exchange({ ...job, endsAt: Date.now() + job.timeoutMs });
  } catch (error) {
    return { kind: 'unavailable', reason: messageOf(error) };
  }
}

function serve(parent: MessagePort, port: MessagePort, signal: Int32Array): void {
  function died(): void {
    signalFrom(signal, WORKER_DIED);
  }
  process.on('uncaughtException', died);
  process.on('unhandledRejection', died);
  process.on('exit', died);
  async function answer({ id, job }: ExchangeRequest): Promise<void> {
    port.postMessage({ id, outcome: await outcomeOf(job) });
    signalFrom(signal, id);
  }
  parent.on('message', (request: ExchangeRequest) => {
    void answer(request);
  });
  signalFrom(signal, WORKER_READY);
}

const signal: unknown = fieldOf(workerData, 'signal');
const replies: unknown = fieldOf(workerData, 'replies');

if (parentPort !== null && signal instanceof Int32Array && replies instanceof MessagePort) {
  serve(parentPort, replies, signal);
}
