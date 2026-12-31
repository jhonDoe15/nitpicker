import { TOOL_RUN_CEILING_MS } from '../../../../../shared/processes/deadlines.mts';
import { workerBridge } from '../../../../../shared/processes/workers/worker-bridge.mts';
import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { runnerEnvironment } from './call-environment.config.mts';
import type { ToolCallTask } from './tool-call-types.mts';

const ANSWER_GRACE_MS = 60_000;
const bridge = workerBridge(checkoutModuleUrl(new URL('tool-calls-worker.mjs', import.meta.url)));

export function toolRunsCeilingMs(tasks: number, limit: number): number {
  return Math.ceil(tasks / Math.max(1, limit)) * TOOL_RUN_CEILING_MS;
}

export function runToolCalls(tasks: readonly ToolCallTask[], limit: number): readonly unknown[] {
  const answer = bridge.ask(
    { tasks: JSON.stringify(tasks), limit, environment: runnerEnvironment() },
    toolRunsCeilingMs(tasks.length, limit) + ANSWER_GRACE_MS,
  );
  if (answer.kind !== 'answer') {
    throw new Error('The Java tool calls did not finish');
  }
  return listOf(fieldOf(answer.reply, 'outcomes'));
}

export function stopToolCalls(): void {
  bridge.stop();
}
