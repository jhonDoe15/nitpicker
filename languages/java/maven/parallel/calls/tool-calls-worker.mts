import { MessagePort, parentPort, workerData } from 'node:worker_threads';
import { TOOL_RUN_CEILING_MS } from '../../../../../shared/processes/deadlines.mts';
import {
  signalFrom,
  WORKER_DIED,
  WORKER_READY,
} from '../../../../../shared/processes/workers/worker-bridge.mts';
import {
  fieldOf,
  listOf,
  messageOf,
  parseJson,
  textOf,
} from '../../../../../shared/values/readers.mts';
import { callPool, type PooledReply } from '../../../builds/host/calls/call-pool.mts';
import { javaOptions } from '../slots/tool-slots.mts';
import type { ToolCallBatch, ToolCallOutcome } from './tool-call-types.mts';

const pool = callPool();

export function outcomeOf(reply: PooledReply): ToolCallOutcome {
  if (reply.unserved === true) {
    return { unserved: true };
  }
  if (reply.status === 0) {
    return {};
  }
  const message = reply.message ?? (reply.stderr.trim() || `exit code ${String(reply.status)}`);
  return { error: { message } };
}

function environmentOf(batch: ToolCallBatch): Record<string, string> {
  const entries = Object.entries(batch.environment).filter(
    (entry): entry is [string, string] => typeof entry[1] === 'string',
  );
  return {
    ...Object.fromEntries(entries),
    JDK_JAVA_OPTIONS: javaOptions(batch.limit, batch.environment),
  };
}

export async function runBatch(batch: ToolCallBatch): Promise<ToolCallOutcome[]> {
  const environment = environmentOf(batch);
  const tasks = listOf(parseJson(batch.tasks)).map((task) => ({
    url: textOf(fieldOf(task, 'url')),
    name: textOf(fieldOf(task, 'name')),
    options: fieldOf(task, 'options'),
  }));
  const outcomes: ToolCallOutcome[] = tasks.map(() => ({}));
  const entries = tasks.entries();
  async function lane(): Promise<void> {
    for (const [index, task] of entries) {
      const reply = await pool.run(
        {
          url: task.url,
          name: task.name,
          arguments: [task.options],
          environment,
          unset: [],
          replaceEnvironment: true,
        },
        TOOL_RUN_CEILING_MS,
      );
      outcomes[index] = outcomeOf(reply);
    }
  }
  await Promise.all(Array.from({ length: Math.min(batch.limit, tasks.length) }, lane));
  return outcomes;
}

function markDied(signal: Int32Array): void {
  pool.stop();
  signalFrom(signal, WORKER_DIED);
}

async function outcomesOf(batch: ToolCallBatch): Promise<ToolCallOutcome[]> {
  try {
    return await runBatch(batch);
  } catch (error) {
    return [{ error: { message: messageOf(error) } }];
  }
}

async function answer(batch: ToolCallBatch, port: MessagePort, signal: Int32Array): Promise<void> {
  try {
    port.postMessage({ id: batch.id, outcomes: await outcomesOf(batch) });
    signalFrom(signal, batch.id);
  } catch (error) {
    process.stderr.write(`the tool calls cannot be answered: ${messageOf(error)}\n`);
    markDied(signal);
  }
}

function serve(parent: MessagePort, port: MessagePort, signal: Int32Array): void {
  function died(): void {
    markDied(signal);
  }
  process.on('uncaughtException', died);
  process.on('unhandledRejection', died);
  process.on('exit', died);
  parent.on('message', (message: ToolCallBatch | { readonly stop: true }) => {
    if ('stop' in message) {
      pool.stop();
      parent.close();
      port.close();
      return;
    }
    void answer(message, port, signal);
  });
  signalFrom(signal, WORKER_READY);
}

const signal: unknown = fieldOf(workerData, 'signal');
const replies: unknown = fieldOf(workerData, 'replies');

if (parentPort !== null && signal instanceof Int32Array && replies instanceof MessagePort) {
  serve(parentPort, replies, signal);
}
