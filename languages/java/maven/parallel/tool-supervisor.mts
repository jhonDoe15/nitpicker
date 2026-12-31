import { type ChildProcess, spawn } from 'node:child_process';
import path from 'node:path';
import { checkoutModulePath } from '../../../../shared/paths/checkout-module.mts';
import { readStandardInput } from '../../../../shared/processes/standard-input.mts';
import {
  fieldOf,
  listOf,
  messageOf,
  parseJson,
  textOf,
} from '../../../../shared/values/readers.mts';
import { TOOL_RUN_CEILING_MS } from '../../../../shared/processes/deadlines.mts';
import { javaOptions } from './slots/tool-slots.mts';
import { withoutEngineLog } from '../../../../shared/engine/notices/crashes/crash-log.mts';

export const SUPERVISOR_FILE = checkoutModulePath(
  path.join(import.meta.dirname, 'supervisor/supervisor-entry.mjs'),
);
const ONE_TOOL = 'one-tool';

type ToolTask = { readonly url: string; readonly name: string; readonly options: unknown };
type ToolOutcome = { readonly error?: unknown };
type ExitStatus = ChildProcess['exitCode'];
type ToolOutput = { readonly stdout: Buffer[]; readonly stderr: Buffer[] };

function failureOf(code: ExitStatus, output: ToolOutput): ToolOutcome {
  if (code === 0) {
    return {};
  }
  const text = Buffer.concat(output.stdout).toString('utf8');
  if (text !== '') {
    const error: unknown = JSON.parse(text);
    return { error };
  }
  return {
    error: {
      message: Buffer.concat(output.stderr).toString('utf8').trim() || `exit code ${String(code)}`,
    },
  };
}

function runTool(task: ToolTask, slots: number): Promise<ToolOutcome> {
  return new Promise((resolve) => {
    const child = spawn(process.execPath, [SUPERVISOR_FILE, ONE_TOOL], {
      stdio: ['pipe', 'pipe', 'pipe'],
      timeout: TOOL_RUN_CEILING_MS,
      env: withoutEngineLog({
        ...process.env,
        JDK_JAVA_OPTIONS: javaOptions(slots, process.env),
      }),
    });
    const output: ToolOutput = { stdout: [], stderr: [] };
    child.stdout.on('data', (chunk: Buffer) => output.stdout.push(chunk));
    child.stderr.on('data', (chunk: Buffer) => output.stderr.push(chunk));
    child.on('error', (error) => {
      resolve({ error: { message: error.message } });
    });
    child.on('close', (code) => {
      resolve(failureOf(code, output));
    });
    child.stdin.end(JSON.stringify(task));
  });
}

async function lane(
  entries: IterableIterator<[number, ToolTask]>,
  { outcomes, slots }: { readonly outcomes: ToolOutcome[]; readonly slots: number },
): Promise<void> {
  for (const [index, task] of entries) {
    outcomes[index] = await runTool(task, slots);
  }
}

export async function superviseTools({
  tasks,
  limit,
}: {
  readonly tasks: readonly ToolTask[];
  readonly limit: number;
}): Promise<ToolOutcome[]> {
  const entries = tasks.entries();
  const outcomes: ToolOutcome[] = tasks.map(() => ({}));
  await Promise.all(
    Array.from({ length: Math.min(limit, tasks.length) }, () =>
      lane(entries, { outcomes, slots: limit }),
    ),
  );
  return outcomes;
}

function taskOf(value: unknown): ToolTask {
  return {
    url: textOf(fieldOf(value, 'url')),
    name: textOf(fieldOf(value, 'name')),
    options: fieldOf(value, 'options'),
  };
}

export type Host = {
  readonly stdin: AsyncIterable<unknown>;
  readonly stdout: { readonly write: (text: string) => unknown };
  readonly fail: () => void;
};

async function runHere({ url, name, options }: ToolTask, host: Host): Promise<void> {
  try {
    const tools: unknown = await import(url);
    const tool = fieldOf(tools, name);
    if (typeof tool !== 'function') {
      throw new TypeError(`${url} has no tool ${name}`);
    }
    Reflect.apply(tool, undefined, [options]);
  } catch (error) {
    host.stdout.write(JSON.stringify({ message: messageOf(error) }));
    host.fail();
  }
}

export async function serveSupervisor([mode]: readonly string[], host: Host): Promise<void> {
  const request = parseJson((await readStandardInput(host.stdin)).toString('utf8'));
  if (mode === ONE_TOOL) {
    await runHere(taskOf(request), host);
    return;
  }
  const outcomes = await superviseTools({
    tasks: listOf(fieldOf(request, 'tasks')).map(taskOf),
    limit: Number(fieldOf(request, 'limit')),
  });
  host.stdout.write(JSON.stringify(outcomes));
}
