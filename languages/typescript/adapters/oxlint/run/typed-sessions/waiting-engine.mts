import { PassThrough } from 'node:stream';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { traceArguments } from '../../../../../../shared/engine/engine-rows.mts';
import { type EngineRun, runEngine } from '../../../../../../shared/engine/engine-run.mts';
import { noteFailedEngine } from '../../../../../../shared/engine/notices/notice-scope.mts';
import { sharedTypedServer } from '../../../../../../shared/engine/typed-server/typed-server.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { typeCheckArguments } from '../../../eslint/carried/type-check-job.mts';
import { withTypescript7Project } from '../../../typecheck/removed-options/typescript7-config.mts';
import { parseJson } from '../../../../../../shared/values/readers.mts';
import { LINT_COMMAND, LINT_STEP } from './lint-step.mts';
import { typescriptFileCount, withTypedSessions } from './typed-sessions.mts';
import { type TypesSource, typesSource } from './types-source.mts';

type Request = {
  readonly projectRoot: string;
  readonly projectConfigPath: string | undefined;
  readonly environment: Environment;
  readonly timeoutMs: number | undefined;
  readonly typedFiles: Promise<number | undefined>;
  /** Whether the lint has questions about the findings, so that the engine stays until `close`. */
  readonly hasQuestions?: boolean | undefined;
};

/** An engine that may start before it is told what to lint. Its answer is undefined when it did not start. */
export type WaitingEngine = {
  readonly lint: (argumentList: readonly string[]) => Promise<EngineRun | undefined>;
  /** Whether it was told what to lint, and to stay for questions about the findings. */
  readonly staysOpen: () => Promise<boolean>;
  /**
   * The engine's answer to an input of the `report-types` check, on the program it linted. Undefined when that is not
   * the program of this tsconfig, or the engine has ended.
   */
  readonly reportTypes: (project: unknown, input: unknown) => Promise<unknown>;
  readonly close: () => void;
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

type Talk = {
  readonly input: PassThrough;
  readonly onLine: (line: string) => void;
  readonly onProject: (project: string) => void;
};

function runOf(start: Start, fileCount: number, talk: Talk): Promise<EngineRun> {
  const { environment, types, binary, timeoutMs } = start;
  const { input, onLine, onProject } = talk;
  return withTypedSessions({ environment, fileCount }, (compilers) =>
    withTypescript7Project(types.project, (project) => {
      onProject(project);
      return runEngine(
        [
          LINT_COMMAND,
          ...typesArguments({ ...types, project }, compilers),
          ...typeCheckArguments(environment),
          ...traceArguments(environment),
          '--rest-on-stdin',
        ],
        { binary, timeoutMs, input, onLine },
      );
    }),
  );
}

type EarlyRun = { readonly ended: Promise<EngineRun> };

async function earlyRun(start: Start, talk: Talk): Promise<EarlyRun | undefined> {
  const { environment, projectRoot, typedFiles } = start;
  const carriesCheck = typeCheckArguments(environment).length > 0;
  const fileCount = carriesCheck ? typescriptFileCount(projectRoot, environment) : await typedFiles;
  return fileCount === undefined ? undefined : { ended: runOf(start, fileCount, talk) };
}

const TOLD = '--told';
const WRITTEN: EngineRun = { status: 0, stdout: '', stderr: '' };

type Hearer = (line: string | undefined) => void;

/** The lines of the engine for those who wait for one, in their order. After its end there is none for anybody. */
function lineQueue() {
  const waiting: Hearer[] = [];
  const state = { isOver: false };
  return {
    next: () =>
      new Promise<string | undefined>((resolve) => {
        if (state.isOver) {
          resolve(undefined);
        } else {
          waiting.push(resolve);
        }
      }),
    hear: (line: string) => {
      waiting.shift()?.(line);
    },
    end: () => {
      state.isOver = true;
      for (const resolve of waiting.splice(0)) {
        resolve(undefined);
      }
    },
  };
}

/**
 * Starts the engine before the lint knows what to ask, so that the engine opens the project meanwhile. It starts once
 * the plan says that a rule which needs types is on for a file of the lint: a lint without one never opens the
 * project. An engine that carries the type check needs the project anyway. It starts right away, and answers the
 * type check also when it gets nothing to lint. An engine whose lint has questions answers `lint` once its findings are
 * written, and keeps one session of the project for them.
 */
export async function withWaitingEngine<Result>(
  request: Request,
  lint: (engine: WaitingEngine | undefined) => Promise<Result>,
): Promise<Result> {
  const start = startOf(request);
  if (start === undefined) {
    return lint(undefined);
  }
  const input = new PassThrough();
  const lines = lineQueue();
  const state: { isAsked: boolean; project?: string } = { isAsked: false };
  const early = earlyRun(start, {
    input,
    onLine: lines.hear,
    onProject: (project) => {
      state.project = project;
    },
  });
  function close(): void {
    input.end();
  }
  async function answered(argumentList: readonly string[]): Promise<EngineRun | undefined> {
    state.isAsked = true;
    const run = await early;
    if (run === undefined || request.hasQuestions !== true) {
      input.end(argumentList.join('\n'));
      return run?.ended;
    }
    const written = lines.next();
    void Promise.allSettled([run.ended]).then(lines.end);
    if (!input.writableEnded) {
      input.write(`${[...argumentList, TOLD].join('\n')}\n`);
    }
    return (await written) === undefined ? run.ended : WRITTEN;
  }
  async function reportTypes(project: unknown, questions: unknown): Promise<unknown> {
    if (project !== state.project || input.writableEnded) {
      return undefined;
    }
    const answer = lines.next();
    input.write(`${JSON.stringify(questions)}\n`);
    const line = await answer;
    return line === undefined ? undefined : (parseJson(line) ?? undefined);
  }
  const engine: WaitingEngine = {
    lint: answered,
    staysOpen: async () =>
      state.isAsked && request.hasQuestions === true && (await early) !== undefined,
    reportTypes,
    close,
  };
  async function lintBeside(): Promise<Result> {
    try {
      return await lint(engine);
    } finally {
      close();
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
