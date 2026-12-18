import { type MessagePort, parentPort, workerData } from 'node:worker_threads';
import { TOOL_RUN_CEILING_MS } from '../../../../../shared/processes/deadlines.mts';
import {
  fieldOf,
  listOf,
  messageOf,
  parseJson,
  textOf,
} from '../../../../../shared/values/readers.mts';
import { callPool, type PooledReply } from '../../../builds/host/calls/call-pool.mts';
import { javaOptions } from '../slots/tool-slots.mts';
import { type ToolCallBatch, type ToolCallOutcome, WORKER_DIED } from './tool-call-types.mts';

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
  const lane = async (): Promise<void> => {
    for (const [index, task] of entries) {
      const reply = await pool.run(
        {
          url: task.url,
          name: task.name,
          arguments: [task.options],
          environment,
          replaceEnvironment: true,
        },
        TOOL_RUN_CEILING_MS,
      );
      outcomes[index] = outcomeOf(reply);
    }
  };
  await Promise.all(Array.from({ length: Math.min(batch.limit, tasks.length) }, lane));
  return outcomes;
}

function serve(parent: MessagePort, port: MessagePort, signal: Int32Array): void {
  const died = (): void => {
    pool.stop();
    Atomics.store(signal, 0, WORKER_DIED);
    Atomics.notify(signal, 0);
  };
  process.on('uncaughtException', died);
  process.on('unhandledRejection', died);
  parent.on('message', (message: ToolCallBatch | { readonly stop: true }) => {
    if ('stop' in message) {
      pool.stop();
      parent.close();
      port.close();
      return;
    }
    void runBatch(message)
      .catch((error: unknown) => [{ error: { message: messageOf(error) } }])
      .then((outcomes) => {
        port.postMessage({ id: message.id, outcomes });
        Atomics.store(signal, 0, message.id);
        Atomics.notify(signal, 0);
      });
  });
}

const signal: unknown = fieldOf(workerData, 'signal');
const replies: unknown = fieldOf(workerData, 'replies');

if (parentPort !== null && signal instanceof Int32Array && replies !== undefined) {
  serve(parentPort as unknown as MessagePort, replies as MessagePort, signal);
}
