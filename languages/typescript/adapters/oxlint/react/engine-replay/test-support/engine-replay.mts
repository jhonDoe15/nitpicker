import { beforeAll } from 'vitest';
import { findEngine } from '../../../../../../../shared/engine/engine-binary.mts';
import type { Environment } from '../../../../../../../shared/processes/environment.mts';
import type { LintMessage } from '../../../plan/oxlint-shapes.mts';
import { createProject, presetModule } from '../../../test-support/oxlint-project.mts';
import {
  removedAfterAll,
  reportedLines,
  writeStubEngine,
} from '../../../test-support/engine-stub.mts';

const REACT_POLICY = [
  `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
  `import { reactScopeConfigFor } from ${presetModule('eslint-config/react/react-scope.mjs')};`,
  `import { resolveLayout } from ${presetModule('layout.mjs')};`,
  'export default [',
  "  { files: ['**/*.{ts,tsx}'], languageOptions: { parser: tseslint.parser } },",
  '  ...(await reactScopeConfigFor(resolveLayout())),',
  '];',
].join('\n');

const COLUMN_SEPARATOR = ' | ';
const RULE_ID_COLUMN = 5;
const NO_LINES = Promise.resolve<string[]>([]);

type ReactApp = {
  readonly react?: string;
  readonly compilerOptions: Readonly<Record<string, unknown>>;
  readonly files: Readonly<Record<string, string>>;
};

/** A temporary React project that lints with the engine-replay policy. */
export function reactAppProject(prefix: string, app: ReactApp): string {
  const { react = '19.0.0', compilerOptions, files } = app;
  return createProject(prefix, {
    'policy.mjs': REACT_POLICY,
    'package.json': JSON.stringify({ name: 'app', dependencies: { react } }),
    'tsconfig.json': JSON.stringify({ compilerOptions }),
    ...files,
  });
}

function ruleLine(file: string, message: LintMessage): string {
  const { ruleId, line, column, endLine, endColumn, message: text } = message;
  return [file, line, column, endLine, endColumn, ruleId, text].join(COLUMN_SEPARATOR);
}

type FamilyReport = {
  readonly patterns: readonly string[];
  readonly families: readonly string[];
  readonly environment: Environment;
};

/** The lines of the rules whose ids start with one of `families`, per engine. */
export function familyReport(
  root: string,
  { patterns, families, environment }: FamilyReport,
): (engine: string, project?: string) => Promise<string[]> {
  return (engine, project = root) =>
    reportedLines({ root: project, patterns, engine, environment }, familyLine(families));
}

/** The report line of a message whose rule id starts with one of `families`; undefined for other rules. */
export function familyLine(
  families: readonly string[],
): (file: string, message: LintMessage) => string | undefined {
  return (file, message) =>
    families.some((family) => String(message.ruleId).startsWith(family))
      ? ruleLine(file, message)
      : undefined;
}

type ReplayRuns = { stubbed: string[]; fromEngine: string[]; fromRules: string[] };

/** Runs the stub, the engine and the rules together: each lint spends seconds loading the policy. */
export async function replayRuns(
  report: (engine: string) => Promise<string[]>,
  { stub, engine, shellStubs }: { stub: string; engine: string | undefined; shellStubs: boolean },
): Promise<ReplayRuns> {
  const [stubbed, fromEngine, fromRules] = await Promise.all([
    shellStubs ? report(stub) : NO_LINES,
    engine === undefined ? NO_LINES : report(engine),
    engine === undefined ? NO_LINES : report('off'),
  ]);
  return { stubbed, fromEngine, fromRules };
}

type HostSetup = {
  readonly stub: string;
  readonly environment: Environment;
  readonly platform: string;
};

/** Fills the returned object once in beforeAll, so test bodies only compare lines. */
export function replayedOnce(
  report: (engine: string) => Promise<string[]>,
  { stub, environment, platform }: HostSetup,
): ReplayRuns {
  const runs: ReplayRuns = { stubbed: [], fromEngine: [], fromRules: [] };
  beforeAll(async () => {
    const found = await replayRuns(report, {
      stub,
      engine: findEngine(environment),
      shellStubs: platform !== 'win32',
    });
    Object.assign(runs, found);
  });
  return runs;
}

/** The distinct rule ids of the lines `familyReport` makes, sorted. */
export function ruleIdsOf(lines: readonly string[]): string[] {
  const ids = lines.map((line) =>
    line
      .split(COLUMN_SEPARATOR)
      .slice(RULE_ID_COLUMN, RULE_ID_COLUMN + 1)
      .join(''),
  );
  return [...new Set(ids)].toSorted((left, right) => left.localeCompare(right));
}

type ReplaySuite = {
  readonly file: string;
  readonly source: readonly string[];
  readonly stub: readonly [
    ruleId: string,
    line: number,
    column: number,
    endLine: number,
    endColumn: number,
  ];
};

type EngineReplay = {
  readonly stubbed: readonly string[];
  readonly fromEngine: readonly string[];
  readonly fromRules: readonly string[];
  readonly ruleIds: readonly string[];
  readonly withoutShell: boolean;
  readonly withoutEngine: boolean;
};

const STUB_MESSAGE = 'reported by the stub engine';

/**
 * One rule family's project (one source file, given as lines, under the shared React policy), a stub
 * engine that reports `stub` in it, and the lint runs, filled once in beforeAll. The family is the
 * stubbed rule id's prefix, `stubbed` keeps only that rule's lines, and `environment` is where the
 * engine is looked up. The family's test file declares its own tests and asserts on these runs.
 */
export function engineReplay(
  { file, source, stub: stubbed }: ReplaySuite,
  environment: Environment,
): EngineReplay {
  const [ruleId, line, column, endLine, endColumn] = stubbed;
  const family = ruleId.slice(0, ruleId.indexOf('/'));
  const { platform } = process;
  const root = reactAppProject(`nitpicker-oxlint-${family}-engine-`, {
    compilerOptions: { types: [], lib: ['ES2022', 'DOM'], jsx: 'react-jsx' },
    files: { [file]: source.join('\n') },
  });
  const stub = writeStubEngine(root, [
    [file, ruleId, line, column, STUB_MESSAGE, endLine, endColumn],
  ]);
  removedAfterAll(root);
  const report = familyReport(root, { patterns: [file], families: [`${family}/`], environment });
  const runs = replayedOnce(report, { stub, environment, platform });
  return {
    get stubbed() {
      return runs.stubbed.filter((reported) => reported.includes(ruleId));
    },
    get fromEngine() {
      return runs.fromEngine;
    },
    get fromRules() {
      return runs.fromRules;
    },
    get ruleIds() {
      return ruleIdsOf(runs.fromEngine);
    },
    withoutShell: platform === 'win32',
    withoutEngine: findEngine(environment) === undefined,
  };
}
