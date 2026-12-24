import { TOOL_RUN_CEILING_MS } from '../../../../../shared/processes/deadlines.mts';
import { serveBridge } from '../../../../../shared/processes/workers/worker-service.mts';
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

async function outcomesOf(batch: ToolCallBatch): Promise<ToolCallOutcome[]> {
  try {
    return await runBatch(batch);
  } catch (error) {
    return [{ error: { message: messageOf(error) } }];
  }
}

serveBridge({
  answer: async (batch: ToolCallBatch) => ({ outcomes: await outcomesOf(batch) }),
  errors: process.stderr,
  end() {
    pool.stop();
  },
});
