import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { traceArguments } from '../../../../../../shared/engine/engine-rows.mts';
import { type EngineRun, runEngine } from '../../../../../../shared/engine/engine-run.mts';
import { noteFailedEngine } from '../../../../../../shared/engine/notices/notice-scope.mts';
import { sharedTypedServer } from '../../../../../../shared/engine/typed-server/typed-server.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { typeCheckArguments } from '../../../eslint/carried/type-check-job.mts';
import { withTypescript7Project } from '../../../typecheck/removed-options/typescript7-config.mts';
import { LINT_COMMAND, LINT_STEP } from './lint-step.mts';
import { typescriptFiles, withTypedSessions } from './typed-sessions.mts';
import { type TypesSource, typesSource } from './types-source.mts';

type Request = {
  readonly projectRoot: string;
  readonly projectConfigPath: string | undefined;
  readonly environment: Environment;
  readonly timeoutMs: number | undefined;
  readonly typedFiles: Promise<number | undefined>;
};

/** An engine that may start before it is told what to lint. Its answer is undefined when it did not start. */
export type WaitingEngine = {
  readonly lint: (argumentList: readonly string[]) => Promise<EngineRun | undefined>;
};

type Start = Request & { readonly binary: string; readonly types: TypesSource };

function startOf(request: Request): Start | undefined {
  const { environment } = request;
  if (sharedTypedServer(environment) !== undefined) {
    return undefined;
  }
  const binary = findEngine(environment);
  const types = typesSource(request);
  return binary === undefined || types === undefined ? undefined : { ...request, binary, types };
}

/** The arguments of a lint call that say which compiler and tsconfig give it types. */
export function typesArguments(types: TypesSource, compilers: readonly string[]): string[] {
  return ['--compiler', types.compiler, '--project', types.project, ...compilers];
}

function runOf(
  start: Start,
  fileCount: number | undefined,
  input: Promise<string>,
): Promise<EngineRun> {
  const { environment, projectRoot, types, binary, timeoutMs } = start;
  function linted() {
    const listed = typescriptFiles(projectRoot, environment);
    return fileCount === undefined ? listed : { ...listed, fileCount };
  }
  return withTypedSessions({ environment, linted }, (compilers) =>
    withTypescript7Project(types.project, (project) =>
      runEngine(
        [
          LINT_COMMAND,
          ...typesArguments({ ...types, project }, compilers),
          ...typeCheckArguments(environment),
          ...traceArguments(environment),
          '--rest-on-stdin',
        ],
        { binary, timeoutMs, input },
      ),
    ),
  );
}

type EarlyRun = { readonly ended: Promise<EngineRun> };

async function earlyRun(start: Start, input: Promise<string>): Promise<EarlyRun | undefined> {
  const { environment, typedFiles } = start;
  const carriesCheck = typeCheckArguments(environment).length > 0;
  const fileCount = carriesCheck ? undefined : await typedFiles;
  if (!carriesCheck && fileCount === undefined) {
    return undefined;
  }
  return { ended: runOf(start, fileCount, input) };
}

/**
 * Starts the engine before the lint knows what to ask, so that the engine opens the project meanwhile. It starts once
 * the plan says that a rule which needs types is on for a file of the lint: a lint without one never opens the
 * project. An engine that carries the type check needs the project anyway. It starts right away, and answers the
 * type check also when it gets nothing to lint.
 */
export async function withWaitingEngine<Result>(
  request: Request,
  lint: (engine: WaitingEngine | undefined) => Promise<Result>,
): Promise<Result> {
  const start = startOf(request);
  if (start === undefined) {
    return lint(undefined);
  }
  const asked = Promise.withResolvers<string>();
  const early = earlyRun(start, asked.promise);
  const state = { isAsked: false };
  async function answered(argumentList: readonly string[]): Promise<EngineRun | undefined> {
    const run = await early;
    state.isAsked = true;
    asked.resolve(argumentList.join('\n'));
    return run?.ended;
  }
  async function lintBeside(): Promise<Result> {
    try {
      return await lint({ lint: answered });
    } finally {
      asked.resolve('');
    }
  }
  async function end(): Promise<EngineRun | undefined> {
    const run = await early;
    return run?.ended;
  }
  const [linted, run] = await Promise.allSettled([lintBeside(), end()]);
  if (linted.status === 'rejected') {
    throw linted.reason;
  }
  if (run.status === 'rejected') {
    throw run.reason;
  }
  if (run.value !== undefined && run.value.status !== 0 && !state.isAsked) {
    noteFailedEngine(LINT_STEP, LINT_COMMAND, run.value);
  }
  return linted.value;
}
