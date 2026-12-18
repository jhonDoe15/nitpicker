import { spawnSync } from 'node:child_process';
import { TOOL_RUN_CEILING_MS } from '../../../../shared/processes/deadlines.mts';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { fieldOf, listOf, textOf } from '../../../../shared/values/readers.mts';
import { toolSlots } from './slots/tool-slots.mts';
import { runToolCalls } from './calls/tool-calls.mts';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';

type ToolRun = (options: Readonly<Record<string, unknown>>) => void;
type ToolTask = {
  readonly run: ToolRun;
  readonly url: string;
  readonly name: string;
  readonly options: Readonly<Record<string, unknown>>;
};
type RunMode = { readonly spawn?: unknown };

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
const CALLS_OFF_VARIABLE = 'NITPICKER_NODE_CALLS_OFF';

function runInProcesses(tasks: readonly ToolTask[]): readonly unknown[] {
  if (process.env[CALLS_OFF_VARIABLE] === '1') {
    return runInSupervisor(tasks);
  }
  const calls = tasks.map(({ url, name, options }) => ({ url, name, options }));
  const served = attempt(() => runToolCalls(calls, toolSlots()));
  if (!served.ok) {
    return runInSupervisor(tasks);
  }
  const unserved = tasks.filter((_, index) => fieldOf(served.value[index], 'unserved') === true);
  if (unserved.length === 0) {
    return served.value;
  }
  const rerun = [...runInSupervisor(unserved)];
  return served.value.map((outcome) =>
    fieldOf(outcome, 'unserved') === true ? rerun.shift() : outcome,
  );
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
