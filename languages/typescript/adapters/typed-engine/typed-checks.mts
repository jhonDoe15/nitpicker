import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { availableParallelism, tmpdir } from 'node:os';
import path from 'node:path';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { traceArguments } from '../../../../shared/engine/engine-rows.mts';
import { runEngineSync } from '../../../../shared/engine/engine-run.mts';
import { pathInside, readTextIfExists } from '../../../../shared/filesystem.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import {
  TYPED_CALL_LIMIT_MS,
  TYPED_SERVER_VARIABLE,
} from '../../../../shared/engine/typed-server/typed-server.mts';
import { fieldOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import { configuredCompiler, nativeCompilerPath, type CompilerRoots } from './compiler-binary.mts';

export type TypedChecksRequest = {
  readonly project: string | ((folder: string) => string);
  readonly checks: readonly string[];
  readonly inputs?: Readonly<Record<string, unknown>>;
  readonly environment: Environment;
  readonly compilerRoots?: CompilerRoots;
};

export type TypedChecksOutcome =
  | {
      readonly checks: Readonly<Record<string, unknown>>;
      readonly report: unknown;
      readonly unavailable?: undefined;
      readonly failed?: undefined;
    }
  | {
      readonly unavailable: string;
      readonly failed?: true;
      readonly checks?: undefined;
      readonly report?: undefined;
    };

const TYPES_UNAVAILABLE = 3;
const SWITCH = 'NITPICKER_TYPED_ENGINE';
const NO_SERVER = new Set(['', 'off']);
const QUEUED_CALL_LIMIT_MS = TYPED_CALL_LIMIT_MS * (availableParallelism() + 1);

type Tools = { readonly engine: string; readonly compiler: string };

function writtenReport(out: string): unknown {
  const text = readTextIfExists(out);
  try {
    return text === '' ? undefined : parseJson(text);
  } catch (error) {
    if (error instanceof SyntaxError) {
      return undefined;
    }
    throw error;
  }
}

function inputArguments(folder: string, inputs: Readonly<Record<string, unknown>>): string[] {
  return Object.entries(inputs).flatMap(([check, input]) => {
    const file = pathInside(folder, `${check}.input.json`);
    if (file === undefined) {
      throw new Error(`The check name ${check} is not a file name`);
    }
    writeFileSync(file, JSON.stringify(input));
    return ['--input', `${check}=${file}`];
  });
}

function sharedServer(environment: Environment): string | undefined {
  const address = environment[TYPED_SERVER_VARIABLE];
  return address === undefined || NO_SERVER.has(address) ? undefined : address;
}

type CallPlan = {
  readonly folder: string;
  readonly out: string;
  readonly server: string | undefined;
};

function engineArguments(
  compiler: string,
  { project, checks, inputs = {}, environment }: TypedChecksRequest,
  { folder, out, server }: CallPlan,
): string[] {
  return [
    'typescript-typed',
    '--compiler',
    compiler,
    '--project',
    typeof project === 'string' ? project : project(folder),
    '--checks',
    checks.join(','),
    ...inputArguments(folder, inputs),
    ...traceArguments(environment),
    '--out',
    out,
    ...(server === undefined ? [] : ['--server', server]),
  ];
}

function failureText(status: number | undefined, stderr: string): string {
  return status === 0
    ? 'the engine wrote no results'
    : `the engine ended with status ${String(status)}: ${stderr.trim()}`;
}

function engineOutcome(
  { engine, compiler }: Tools,
  request: TypedChecksRequest,
  folder: string,
): TypedChecksOutcome {
  const server = sharedServer(request.environment);
  const out = path.join(folder, 'report.json');
  const { status, stderr } = runEngineSync(
    engineArguments(compiler, request, { folder, out, server }),
    {
      binary: engine,
      timeoutMs: server === undefined ? TYPED_CALL_LIMIT_MS : QUEUED_CALL_LIMIT_MS,
    },
  );
  if (status === TYPES_UNAVAILABLE) {
    return { unavailable: textOf(stderr.trim().split('\n').at(-1)) };
  }
  const report = status === 0 ? writtenReport(out) : undefined;
  const results = fieldOf(report, 'checks');
  if (typeof results === 'object' && results !== null) {
    return { checks: { ...results }, report };
  }
  return { failed: true, unavailable: failureText(status, stderr) };
}

function toolsIn(request: TypedChecksRequest): Tools | { readonly unavailable: string } {
  const { environment } = request;
  const engine = findEngine(environment);
  const roots = {
    compiler: configuredCompiler(environment),
    environment,
    ...request.compilerRoots,
  };
  const compiler = engine === undefined ? undefined : nativeCompilerPath(roots);
  if (engine !== undefined && compiler !== undefined) {
    return { engine, compiler };
  }
  const missing = roots.compiler === 'tsrs' ? 'no tsrs compiler' : 'no TypeScript 7 compiler';
  const unavailable = engine === undefined ? 'no engine binary' : missing;
  if (environment[SWITCH] === 'required') {
    throw new Error(`${SWITCH}=required, but there is ${unavailable}`);
  }
  return { unavailable };
}

export function runTypedChecks(request: TypedChecksRequest): TypedChecksOutcome {
  const { environment } = request;
  if (environment[SWITCH] === 'off') {
    return { unavailable: `${SWITCH}=off` };
  }
  const tools = toolsIn(request);
  if ('unavailable' in tools) {
    return tools;
  }
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-typed-'));
  try {
    const outcome = engineOutcome(tools, request, folder);
    if (outcome.failed === true && environment[SWITCH] === 'required') {
      throw new Error(`${SWITCH}=required, but ${outcome.unavailable}`);
    }
    return outcome;
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

export type TypedCheckPart = {
  readonly check: string;
  readonly input: unknown;
  readonly project: unknown;
};

type IndexedPart = { readonly index: number; readonly part: TypedCheckPart };

function projectGroups(parts: readonly TypedCheckPart[]): Map<string, IndexedPart[]> {
  const groups = new Map<string, IndexedPart[]>();
  for (const [index, part] of parts.entries()) {
    const key = JSON.stringify(part.project);
    const group = groups.get(key);
    if (group === undefined) {
      groups.set(key, [{ index, part }]);
    } else {
      group.push({ index, part });
    }
  }
  return groups;
}

export function runTypedCheckParts(
  parts: readonly TypedCheckPart[],
  environment: Environment,
): unknown[] {
  const results: unknown[] = parts.map(() => undefined);
  for (const [project, grouped] of projectGroups(parts)) {
    const outcome = runTypedChecks({
      project(folder) {
        const configPath = path.join(folder, 'tsconfig.json');
        writeFileSync(configPath, project);
        return configPath;
      },
      checks: grouped.map(({ part }) => part.check),
      inputs: Object.fromEntries(grouped.map(({ part }) => [part.check, part.input])),
      environment,
    });
    for (const { index, part } of grouped) {
      results[index] = outcome.checks?.[part.check];
    }
  }
  return results;
}
