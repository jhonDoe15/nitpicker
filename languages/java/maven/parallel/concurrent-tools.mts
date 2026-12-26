import { spawnSync } from 'node:child_process';
import { TOOL_RUN_CEILING_MS } from '../../../../shared/processes/deadlines.mts';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { fieldOf, listOf, textOf } from '../../../../shared/values/readers.mts';
import { toolSlots } from './slots/tool-slots.mts';
import { runToolCalls } from './calls/tool-calls.mts';
import { callsAreOff } from './calls/call-environment.config.mts';
import type { JavaSpawn } from '../../adapters/typed/java-values.mts';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';

type ToolRun = (options: Readonly<Record<string, unknown>> & { readonly spawn: JavaSpawn }) => void;
export type ToolTask = {
  readonly run: ToolRun;
  readonly url: string;
  readonly name: string;
  readonly options: Readonly<Record<string, unknown>>;
};
type RunMode = { readonly spawn?: JavaSpawn | undefined };

const SUPERVISOR_URL = textOf(
  checkoutModuleUrl(new URL('tool-supervisor.mjs', import.meta.url)).href,
);
const SUPERVISOR_SOURCE = [
  `import { superviseTools } from ${JSON.stringify(SUPERVISOR_URL)};`,
  'const chunks = [];',
  'for await (const chunk of process.stdin) chunks.push(chunk);',
  "const outcomes = await superviseTools(JSON.parse(Buffer.concat(chunks).toString('utf8')));",
  'process.stdout.write(JSON.stringify(outcomes));',
].join('\n');
const MAX_OUTCOME_BYTES = 16 * 1024 * 1024;

export function rerunUnserved(
  tasks: readonly ToolTask[],
  served: readonly unknown[],
  rerunner: (rerunTasks: readonly ToolTask[]) => readonly unknown[],
): readonly unknown[] {
  function isUnserved(index: number): boolean {
    return fieldOf(served[index], 'unserved') === true;
  }
  const unserved = tasks.filter((_, index) => isUnserved(index));
  if (unserved.length === 0) {
    return served;
  }
  const rerun = rerunner(unserved);
  const merged = [...served];
  for (const [offset, index] of [...merged.keys()].filter(isUnserved).entries()) {
    merged[index] = rerun[offset];
  }
  return merged;
}

function runInProcesses(tasks: readonly ToolTask[]): readonly unknown[] {
  if (callsAreOff()) {
    return runInSupervisor(tasks);
  }
  const calls = tasks.map(({ url, name, options }) => ({ url, name, options }));
  const served = attempt(() => runToolCalls(calls, toolSlots()));
  return served.ok ? rerunUnserved(tasks, served.value, runInSupervisor) : runInSupervisor(tasks);
}

function runInSupervisor(tasks: readonly ToolTask[]): readonly unknown[] {
  const result = spawnSync(process.execPath, ['--input-type=module', '--eval', SUPERVISOR_SOURCE], {
    input: JSON.stringify({
      tasks: tasks.map(({ url, name, options }) => ({ url, name, options })),
      limit: toolSlots(),
    }),
    encoding: 'utf8',
    maxBuffer: MAX_OUTCOME_BYTES,
    timeout: TOOL_RUN_CEILING_MS,
  });
  if (result.error !== undefined) {
    throw result.error;
  }
  if (result.status !== 0) {
    throw new Error(`The Java tool supervisor failed: ${result.stderr.trim()}`);
  }
  const outcomes: unknown = JSON.parse(result.stdout);
  return listOf(outcomes);
}

export function runToolsConcurrently(tasks: readonly ToolTask[], { spawn }: RunMode = {}): void {
  if (spawn !== undefined) {
    for (const task of tasks) {
      task.run({ ...task.options, spawn });
    }
    return;
  }
  const failure = runInProcesses(tasks)
    .map((outcome) => fieldOf(outcome, 'error'))
    .find((error) => error !== undefined);
  if (failure !== undefined) {
    throw new Error(textOf(fieldOf(failure, 'message')));
  }
}
