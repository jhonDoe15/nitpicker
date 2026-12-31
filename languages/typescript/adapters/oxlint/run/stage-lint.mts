import { availableParallelism } from 'node:os';
import { machineMemory } from '../../../../../shared/processes/machine-capacity.mts';
import { type LintResult, type Naming, diagnosticsOf } from '../plan/oxlint-shapes.mts';
import { eslintShapedResults } from '../oxlint-diagnostics.mts';
import { oxlintCommand, packagedOxlint, spawnJsonAsync } from '../oxlint-process.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import type { StageConfig } from '../stage/oxlint-stage.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';
import { mergedPassResults } from './pass-directives.mts';
import { nativeCompilerPath } from '../../typed-engine/compiler-binary.mts';
import { lintInPrograms } from '../programs/type-aware-programs.mts';
import { withTypedLinter } from '../programs/typed-linter/typed-linter.mts';
import { passLinterOf } from '../programs/typed-linter/typed-linter-choice.mts';
import type { LintedPass, ReplayHook } from './replay/replay-pass.mts';
import { type FanOut, stepFanOut } from '../../../../../shared/processes/memory/leased-fan-out.mts';

export type LintTiming = {
  readonly environment: Environment;
  readonly timeoutMs: number | undefined;
};

/** The results of the files a pass has linted before, for those it linted with the same rules. */
export type EarlyResults = {
  readonly covers: (file: string, ruleSet: string | undefined) => boolean;
  readonly resultOf: (file: string) => readonly LintResult[];
};

export type StageRun = LintTiming & {
  readonly stage: string;
  readonly naming: Naming;
  readonly replay?: ReplayHook | undefined;
  readonly unfilteredKeys: boolean;
  readonly early?: EarlyResults | undefined;
};

export type ReportSpawner = typeof spawnJsonAsync;

const MAX_ARGUMENT_BYTES = 1024 * 1024;
const MIN_FILES_PER_SLICE = 200;
const GIB = 1024 ** 3;
const MEMORY_PER_SLICE = 1.5 * GIB;
const LINT_MEMORY_PERCENT = 75;
const PROGRAM_BYTES_PER_FILE = 0.75 * 1024 ** 2;
const MEGABYTES_PER_SLICE = MEMORY_PER_SLICE / 1024 ** 2;

function runsBesideTypeChecks(fileCount: number, memory = machineMemory()): boolean {
  return 2 * fileCount * PROGRAM_BYTES_PER_FILE <= (memory * LINT_MEMORY_PERCENT) / 100;
}

type Settled = PromiseSettledResult<LintResult[]>;

export async function settledBeside(
  lint: () => Promise<LintResult[]>,
  residual: () => Promise<LintResult[]>,
  { configs }: { readonly configs: readonly StageConfig[] },
): Promise<readonly [Settled, Settled]> {
  const fileCount = new Set(configs.flatMap(({ files }) => files)).size;
  if (runsBesideTypeChecks(fileCount)) {
    const [linted, rest] = await Promise.allSettled([lint(), residual()]);
    return [linted, rest];
  }
  const [linted] = await Promise.allSettled([lint()]);
  if (linted.status === 'rejected') {
    return [linted, { status: 'fulfilled', value: [] }];
  }
  const [rest] = await Promise.allSettled([residual()]);
  return [linted, rest];
}

function stageLinter(
  run: StageRun,
  { configPath, typeAware, loadsPlugins }: StageConfig,
  spawnReport: ReportSpawner,
): (files: readonly string[]) => Promise<LintResult[]> {
  return (files) => lintStage({ ...run, configPath, files, typeAware, loadsPlugins }, spawnReport);
}

function valuesOrFirstFailure<Value>(outcomes: readonly PromiseSettledResult<Value>[]): Value[] {
  return outcomes.map((outcome) => {
    if (outcome.status === 'rejected') {
      throw outcome.reason;
    }
    return outcome.value;
  });
}

type Lanes = { readonly spawnReport: ReportSpawner; readonly fanOut: FanOut };

function withEarlyResults(
  early: EarlyResults | undefined,
  config: StageConfig,
): { readonly known: readonly LintResult[]; readonly left: StageConfig } {
  const covered = coveredEarly(early, config);
  return early === undefined || covered.size === 0
    ? { known: [], left: config }
    : {
        known: [...covered].flatMap((file) => early.resultOf(file)),
        left: { ...config, files: config.files.filter((file) => !covered.has(file)) },
      };
}

export function coveredEarly(
  early: EarlyResults | undefined,
  { files, typeAware, ruleSets }: StageConfig,
): ReadonlySet<string> {
  return new Set(
    early === undefined || typeAware
      ? []
      : files.filter((file) => early.covers(file, ruleSets.get(file))),
  );
}

async function lintConfig(
  run: StageRun,
  config: StageConfig,
  { spawnReport, fanOut }: Lanes,
): Promise<LintedPass> {
  const lintFiles = stageLinter(run, config, spawnReport);
  const { known, left } = withEarlyResults(run.early, config);
  const reports = await Promise.allSettled(
    config.typeAware
      ? [
          fanOut(() =>
            lintInPrograms(
              {
                ...run,
                files: config.files,
                compiler: nativeCompilerPath(),
                linter: passLinterOf(run).name,
              },
              lintFiles,
            ),
          ),
        ]
      : fileSlices(left).map((slice) => fanOut(() => lintFiles(slice))),
  );
  return {
    typeAware: config.typeAware,
    files: config.files,
    results: [...known, ...valuesOrFirstFailure(reports).flat()],
  };
}

async function lintBeside(
  run: StageRun,
  configs: readonly StageConfig[],
  lanes: Lanes,
): Promise<LintedPass[]> {
  const passes: Promise<LintedPass>[] = [];
  const typeAwareFirst = configs
    .map((config, index) => ({ config, index }))
    .sort((left, right) => Number(right.config.typeAware) - Number(left.config.typeAware));
  for (const { config, index } of typeAwareFirst) {
    passes[index] = lintConfig(run, config, lanes);
  }
  return valuesOrFirstFailure(await Promise.allSettled(passes));
}

async function lintInTurn(
  run: StageRun,
  configs: readonly StageConfig[],
  lanes: Lanes,
): Promise<LintedPass[]> {
  const passes: LintedPass[] = [];
  for (const config of configs) {
    passes.push(await lintConfig(run, config, lanes));
  }
  return passes;
}

/**
 * Lints the stage configs. When the memory admission of `settledBeside` allows it, the
 * type-aware config starts beside the plain one instead of after it, so the wall time is
 * the longest pass rather than the sum; each config keeps its own slice count, so the
 * number of processes per config does not change. Otherwise the configs run one by one.
 * Under the analyzer scheduler, every oxlint process past the first takes its memory from the
 * run's ledger before it starts, so the processes start only as fast as memory frees up; the
 * type-aware pass, the longest, is the first in line.
 * Every pass is awaited before a failure is thrown, so no process outlives the call.
 */
export async function lintConfigs({
  configs,
  memory = machineMemory(),
  spawnReport = spawnJsonAsync,
  fanOut,
  ...run
}: StageRun & {
  readonly configs: readonly StageConfig[];
  readonly memory?: number;
  readonly spawnReport?: ReportSpawner | undefined;
  readonly fanOut?: FanOut | undefined;
}): Promise<LintResult[]> {
  const fileCount = new Set(configs.flatMap(({ files }) => files)).size;
  const lint = runsBesideTypeChecks(fileCount, memory) ? lintBeside : lintInTurn;
  const lanes = {
    spawnReport,
    fanOut: fanOut ?? stepFanOut(run.environment, MEGABYTES_PER_SLICE),
  };
  const passes = await lint(run, configs, lanes);
  return mergedPassResults(run.replay?.(passes) ?? passes);
}

export function sliceCount(
  fileCount: number,
  cpus = availableParallelism(),
  memory = machineMemory(),
): number {
  const byMemory = Math.floor((memory * LINT_MEMORY_PERCENT) / 100 / MEMORY_PER_SLICE);
  return Math.max(1, Math.min(cpus, byMemory, Math.floor(fileCount / MIN_FILES_PER_SLICE)));
}

function fileSlices({ files, loadsPlugins }: StageConfig): string[][] {
  if (files.length === 0) {
    return [];
  }
  const count = loadsPlugins ? sliceCount(files.length) : 1;
  return Array.from({ length: count }, (_slice, index) =>
    files.filter((_file, position) => position % count === index),
  );
}

type StagePass = StageRun & {
  readonly configPath: string;
  readonly files: readonly string[];
  readonly typeAware: boolean;
  readonly loadsPlugins: boolean;
};

async function lintChunk(
  { stage, configPath, typeAware, loadsPlugins, naming, environment, timeoutMs }: StagePass,
  spawnReport: ReportSpawner,
  { chunk, linter }: { readonly chunk: readonly string[]; readonly linter: Environment },
): Promise<LintResult[]> {
  const { command, prefix } = loadsPlugins ? packagedOxlint() : oxlintCommand(environment);
  const report = await spawnReport(
    [
      ...prefix,
      '--config',
      configPath,
      '--format',
      'json',
      '--no-ignore',
      '--disable-nested-config',
      '--report-unused-disable-directives',
      ...(typeAware ? ['--type-aware'] : []),
      ...chunk,
    ],
    {
      command,
      cwd: stage,
      env: { ...environment, ...linter },
      context: 'oxlint',
      timeoutMs,
      acceptedStatuses: [0, 1],
    },
  );
  return eslintShapedResults(stage, diagnosticsOf(report), { naming, listed: chunk });
}

async function lintStage(pass: StagePass, spawnReport: ReportSpawner): Promise<LintResult[]> {
  const results: LintResult[] = [];
  for (const chunk of argumentChunks(pass.files)) {
    appendAll(
      results,
      pass.typeAware
        ? await withTypedLinter(pass, (linter) => lintChunk(pass, spawnReport, { chunk, linter }))
        : await lintChunk(pass, spawnReport, { chunk, linter: {} }),
    );
  }
  return results;
}

function argumentChunks(files: readonly string[]): string[][] {
  const chunks: string[][] = [];
  let current: string[] = [];
  let size = 0;
  for (const file of files) {
    const bytes = Buffer.byteLength(file, 'utf8');
    if (size + bytes > MAX_ARGUMENT_BYTES && current.length > 0) {
      chunks.push(current);
      current = [];
      size = 0;
    }
    current.push(file);
    size += bytes + 1;
  }
  if (current.length > 0) {
    chunks.push(current);
  }
  return chunks;
}
