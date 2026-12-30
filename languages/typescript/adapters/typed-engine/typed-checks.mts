import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { rm } from 'node:fs/promises';
import path from 'node:path';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../core/tooling/temporary-files.mts';
import { runTemporaryFolder } from '../../../../shared/processes/run-folder/run-folder.mts';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { NO_ENGINE_REASON } from '../../../../shared/engine/notices/engine-notices.mts';
import {
  noteEngineFailure,
  noteMissingEngine,
  UNANSWERED,
} from '../../../../shared/engine/notices/notice-scope.mts';
import { traceArguments } from '../../../../shared/engine/engine-rows.mts';
import { type EngineRun, runEngine, runEngineSync } from '../../../../shared/engine/engine-run.mts';
import { pathInside, readTextIfExists } from '../../../../shared/filesystem.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import {
  QUEUED_CALL_LIMIT_MS,
  TYPED_CALL_LIMIT_MS,
  sharedTypedServer,
} from '../../../../shared/engine/typed-server/typed-server.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';
import { parseJsonText } from '../../preset/eslint-plugin/fixes/support/project/read-file.mts';
import { configuredCompiler, nativeCompilerPath, type CompilerRoots } from './compiler-binary.mts';
import { javascriptOracle } from '../../../../shared/engine/notices/javascript-oracle.mts';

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
      readonly missing?: undefined;
    }
  | {
      readonly unavailable: string;
      readonly failed?: true;
      readonly missing?: true;
      readonly checks?: undefined;
      readonly report?: undefined;
    };

const TYPES_UNAVAILABLE = 3;
const SWITCH = 'NITPICKER_TYPED_ENGINE';

type Tools = { readonly engine: string; readonly compiler: string };

function writtenReport(out: string): unknown {
  const parsed = parseJsonText(readTextIfExists(out));
  return parsed.kind === 'json' ? parsed.value : undefined;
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

type Call = {
  readonly out: string;
  readonly argumentList: string[];
  readonly timeoutMs: number;
};

function callOf(tools: Tools, request: TypedChecksRequest, folder: string): Call {
  const server = sharedTypedServer(request.environment);
  const out = path.join(folder, 'report.json');
  return {
    out,
    argumentList: engineArguments(tools.compiler, request, { folder, out, server }),
    timeoutMs: server === undefined ? TYPED_CALL_LIMIT_MS : QUEUED_CALL_LIMIT_MS,
  };
}

function outcomeOf(
  { environment }: TypedChecksRequest,
  { out }: Call,
  { status, stderr }: EngineRun,
): TypedChecksOutcome {
  if (status === TYPES_UNAVAILABLE) {
    return { unavailable: textOf(stderr.trim().split('\n').at(-1)) };
  }
  const report = status === 0 ? writtenReport(out) : undefined;
  const results = fieldOf(report, 'checks');
  if (typeof results === 'object' && results !== null) {
    return { checks: { ...results }, report };
  }
  const unavailable = failureText(status, stderr);
  if (environment[SWITCH] === 'required') {
    throw new Error(`${SWITCH}=required, but ${unavailable}`);
  }
  return { failed: true, unavailable };
}

function toolsIn(
  request: TypedChecksRequest,
): Tools | { readonly unavailable: string; readonly missing?: true } {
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
  const noCompiler = roots.compiler === 'tsrs' ? 'no tsrs compiler' : 'no TypeScript 7 compiler';
  const unavailable = engine === undefined ? 'no engine binary' : noCompiler;
  if (environment[SWITCH] === 'required') {
    throw new Error(`${SWITCH}=required, but there is ${unavailable}`);
  }
  return engine === undefined ? { unavailable: NO_ENGINE_REASON, missing: true } : { unavailable };
}

function toolsFor(request: TypedChecksRequest): ReturnType<typeof toolsIn> {
  if (javascriptOracle()) {
    return { unavailable: 'the JavaScript oracle answers' };
  }
  return request.environment[SWITCH] === 'off'
    ? { unavailable: `the typed engine is off (${SWITCH}=off)`, missing: true }
    : toolsIn(request);
}

function requestFolder(): string {
  return mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-typed-'));
}

export function runTypedChecks(request: TypedChecksRequest): TypedChecksOutcome {
  const tools = toolsFor(request);
  if ('unavailable' in tools) {
    return tools;
  }
  const folder = requestFolder();
  try {
    const call = callOf(tools, request, folder);
    const { argumentList, timeoutMs } = call;
    const run = runEngineSync(argumentList, { binary: tools.engine, timeoutMs });
    return outcomeOf(request, call, run);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

/** Asks an engine that has a program open anyway. Undefined when that is not the program of the request. */
export type OpenProgram = (
  request: TypedChecksRequest,
) => Promise<Readonly<Record<string, unknown>> | undefined>;

/** `runTypedChecks` for a caller that has other work to do meanwhile. */
export async function runTypedChecksBeside(
  request: TypedChecksRequest,
  open?: OpenProgram,
): Promise<TypedChecksOutcome> {
  const tools = toolsFor(request);
  if ('unavailable' in tools) {
    return tools;
  }
  const checks = await open?.(request);
  if (checks !== undefined) {
    return { checks, report: { checks } };
  }
  const folder = trackTemporaryPath(requestFolder());
  try {
    const call = callOf(tools, request, folder);
    const { argumentList, timeoutMs } = call;
    const run = await runEngine(argumentList, { binary: tools.engine, timeoutMs });
    return outcomeOf(request, call, run);
  } finally {
    await rm(folder, { recursive: true, force: true });
    untrackTemporaryPath(folder);
  }
}

const TYPED_STEP = {
  step: 'typescript-typed',
  tool: 'typescript',
  label: 'the JavaScript TypeScript compiler',
  unchecked: 'The typed fact checks (unused API, design signals, public contract use)',
};

export function noteIfUnanswered(outcome: TypedChecksOutcome): boolean {
  if (outcome.failed === true) {
    noteEngineFailure(TYPED_STEP, outcome.unavailable);
    return true;
  }
  if (outcome.missing === true) {
    noteMissingEngine(TYPED_STEP, outcome.unavailable);
    return true;
  }
  return false;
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
  for (const grouped of projectGroups(parts).values()) {
    const outcome = runTypedChecks({
      project(folder) {
        const configPath = path.join(folder, 'tsconfig.json');
        writeFileSync(configPath, `${JSON.stringify(grouped[0]?.part.project, null, 2)}\n`);
        return configPath;
      },
      checks: grouped.map(({ part }) => part.check),
      inputs: Object.fromEntries(grouped.map(({ part }) => [part.check, part.input])),
      environment,
    });
    const unanswered = noteIfUnanswered(outcome);
    for (const { index, part } of grouped) {
      results[index] = unanswered ? UNANSWERED : outcome.checks?.[part.check];
    }
  }
  return results;
}
