import { spawnSyncWithOutputFile } from '../tooling/output-file/output-file.mts';
import { TOOL_TIMEOUT_MS } from '../../shared/processes/deadlines.mts';
import { fixTypeScript } from '../../languages/typescript/fix/typescript-fix.mts';
import { dryRun as untypedDryRun } from './dry-run/dry-run.mts';
import {
  createJournal as untypedCreateJournal,
  journalWriter as untypedJournalWriter,
} from './dry-run/journal.mts';
import { fixerError as untypedFixerError } from './tool-steps/commands/fix-command.mts';
import { directWriter as untypedDirectWriter } from './engine/writer.mts';
import { lowerBaseline as untypedLowerBaseline } from './all-files/lower-baseline.mts';
import { verifyFixes as untypedVerifyFixes } from './verify/verify-fixes.mts';
import { languageFixer } from './language-fixers.mts';
import { allRecipes } from './engine/all-recipes.mts';
import { emptyRuleNotes as untypedEmptyRuleNotes } from './status/rule-notes.mts';
import { fieldOf } from '../../shared/values/readers.mts';
import type { Journal, LeftOutFix } from './dry-run/journal-types.mts';
import type {
  DryRunPlan,
  FixInvocation,
  FixOutcome,
  FixSettings,
  FixWriter,
} from './typed/fix-types.mts';

const MAX_OUTPUT_BYTES = 50 * 1024 * 1024;

type Executor = (invocation: FixInvocation) => unknown;
type RolledBack = {
  readonly files: readonly string[];
  readonly recipe: string;
  readonly whole: boolean;
};
type Verified = { readonly result: FixOutcome; readonly leftOut: readonly LeftOutFix[] };

type RunOptions = {
  readonly repositoryRoot: string;
  readonly projectRoot: string;
  readonly baseRef: unknown;
  readonly executeFixCommand: Executor | undefined;
  readonly headPolicy: unknown;
  readonly config: unknown;
  readonly scope: unknown;
  readonly environment: NodeJS.ProcessEnv;
  readonly spawnEnvironment: NodeJS.ProcessEnv | undefined;
  readonly dryRun: boolean;
  readonly selectedRules: readonly string[];
  readonly allFiles: boolean;
  readonly recipes: unknown;
  readonly analyzeFixes: unknown;
  readonly verifyMode: 'full' | 'narrow';
};

export type FixOptions = Omit<RunOptions, 'selectedRules'> & {
  readonly selectedRules: readonly string[] | undefined;
};

const dryRun: (options: {
  readonly repositoryRoot: string;
  readonly journal: Journal;
  readonly run: () => Promise<FixOutcome>;
}) => Promise<{ readonly result: FixOutcome; readonly recovered: readonly string[] } & DryRunPlan> =
  untypedDryRun;
const createJournal: (projectRoot: string) => Journal = untypedCreateJournal;
const journalWriter: (journal: Journal) => FixWriter = untypedJournalWriter;
const directWriter: (projectRoot: string) => FixWriter = untypedDirectWriter;
const fixerError: (tool: string, error: unknown) => unknown = untypedFixerError;
const verifyFixes: (options: {
  readonly journal: Journal;
  readonly analyze: unknown;
  readonly mode: string;
  readonly rollback: 'whole-files' | 'bad-fixes';
}) => Promise<{
  readonly rolledBack: readonly RolledBack[];
  readonly leftOut: readonly LeftOutFix[];
  readonly notes: readonly string[];
}> = untypedVerifyFixes;
const lowerBaseline: (options: {
  readonly projectRoot: string;
  readonly writer: FixWriter;
  readonly config: unknown;
  readonly selectedRules: readonly string[];
  readonly fixedFindings: readonly string[];
}) => {
  readonly notes: readonly string[];
  readonly changed: readonly string[];
  readonly errors: readonly string[];
} = untypedLowerBaseline;
const emptyRuleNotes: (options: {
  readonly selectedRules: readonly string[];
  readonly preset: string | undefined;
  readonly recipes: unknown;
  readonly result: FixOutcome;
}) => readonly string[] = untypedEmptyRuleNotes;
const spawn: (command: string, args: readonly string[], options: object) => unknown =
  spawnSyncWithOutputFile;

function presetOf(config: unknown): string | undefined {
  if (typeof config !== 'object' || config === null || !('preset' in config)) {
    return undefined;
  }
  return typeof config.preset === 'string' ? config.preset : undefined;
}

function spawnEnvironment(
  baseEnvironment: NodeJS.ProcessEnv | undefined,
  overrides: NodeJS.ProcessEnv | undefined,
): NodeJS.ProcessEnv | undefined {
  const added = overrides ?? {};
  if (baseEnvironment === undefined && Object.keys(added).length === 0) {
    return undefined;
  }
  return { ...baseEnvironment, ...added };
}

export function spawnInvocation(
  { command, args, cwd, input, environment, shell, timeout = TOOL_TIMEOUT_MS }: FixInvocation,
  baseEnvironment: NodeJS.ProcessEnv | undefined,
  spawnProcess: typeof spawn = spawn,
): unknown {
  return spawnProcess(command, args, {
    cwd,
    input,
    shell: shell === true,
    timeout,
    env: spawnEnvironment(baseEnvironment, environment),
    encoding: 'utf8',
    maxBuffer: MAX_OUTPUT_BYTES,
  });
}

function fixOnce(options: RunOptions, writer: FixWriter): FixOutcome {
  const settings: FixSettings = {
    ...options,
    writer,
    executeFixCommand: (invocation) =>
      options.executeFixCommand?.(invocation) ??
      spawnInvocation(invocation, options.spawnEnvironment),
  };
  const fixer = languageFixer(presetOf(options.config));
  return fixer === undefined ? fixTypeScript(settings) : fixer(settings);
}

function rewroteAny(note: string, names: ReadonlySet<string>): boolean {
  return [...names].some((name) => note.endsWith(` rewrote ${name}`));
}

function isUndone(line: string, rolledBack: readonly RolledBack[]): boolean {
  return rolledBack.some(
    ({ recipe, whole, files }) =>
      line.endsWith(`(${recipe})`) && (whole || files.some((name) => line.startsWith(`${name}:`))),
  );
}

function withoutUndone(result: FixOutcome, rolledBack: readonly RolledBack[]): FixOutcome {
  const undone = new Set(rolledBack.flatMap(({ files }) => files));
  return {
    ...result,
    fixedFiles: result.fixedFiles.filter((name) => !undone.has(name)),
    ...(result.fixedFindings === undefined
      ? {}
      : { fixedFindings: result.fixedFindings.filter((line) => !isUndone(line, rolledBack)) }),
    notes: (result.notes ?? []).filter((note) => !rewroteAny(note, undone)),
  };
}

function leftOutNote({ path: name, line, tool, rule, reason }: LeftOutFix): string {
  return `--fix left out the fix of ${name}:${String(line)} ${tool}/${rule}: ${reason}`;
}

function errorKey(error: unknown): string {
  return `${String(fieldOf(error, 'tool'))}\0${String(fieldOf(error, 'message'))}`;
}

function merged(earlier: FixOutcome | undefined, fixed: FixOutcome): FixOutcome {
  if (earlier === undefined) {
    return fixed;
  }
  const errors = new Map(
    [...earlier.toolErrors, ...fixed.toolErrors].map((error) => [errorKey(error), error]),
  );
  return {
    ...fixed,
    toolErrors: [...errors.values()],
    fixedFiles: [...new Set([...earlier.fixedFiles, ...fixed.fixedFiles])],
    fixedFindings: [...new Set([...(earlier.fixedFindings ?? []), ...(fixed.fixedFindings ?? [])])],
    notes: [...(earlier.notes ?? []), ...(fixed.notes ?? [])],
  };
}

async function fixVerified(
  options: RunOptions,
  journal: Journal,
  earlier?: FixOutcome,
): Promise<Verified> {
  const fixed = fixOnce(options, journalWriter(journal));
  if (options.analyzeFixes === undefined) {
    return { result: fixed, leftOut: [] };
  }
  const { rolledBack, leftOut, notes } = await verifyFixes({
    journal,
    analyze: options.analyzeFixes,
    mode: options.verifyMode,
    rollback: earlier === undefined ? 'bad-fixes' : 'whole-files',
  });
  const result = withoutUndone(merged(earlier, fixed), rolledBack);
  const undone = new Set(rolledBack.flatMap(({ files }) => files));
  const kept = journal.leftOut.filter(({ path: name }) => !undone.has(name)).map(leftOutNote);
  return {
    result: { ...result, notes: [...new Set([...(result.notes ?? []), ...notes, ...kept])] },
    leftOut,
  };
}

async function fixNarrowing(options: RunOptions, journal: Journal): Promise<FixOutcome> {
  const first = await fixVerified(options, journal);
  if (first.leftOut.length === 0) {
    return first.result;
  }
  narrowJournal(journal, first.leftOut);
  return (await fixVerified(options, journal, first.result)).result;
}

function narrowJournal(journal: Journal, leftOut: readonly LeftOutFix[]): void {
  journal.leftOut = leftOut;
}

function withLoweredBaseline(
  options: RunOptions,
  writer: FixWriter,
  result: FixOutcome,
): FixOutcome {
  if (!options.allFiles) {
    return result;
  }
  const { notes, changed, errors } = lowerBaseline({
    projectRoot: options.projectRoot,
    writer,
    config: options.config,
    selectedRules: options.selectedRules,
    fixedFindings: result.fixedFindings ?? [],
  });
  return {
    ...result,
    fixedFiles: [...result.fixedFiles, ...changed],
    toolErrors: [
      ...result.toolErrors,
      ...errors.map((message) => fixerError('fix-baseline', new Error(message))),
    ],
    notes: [...(result.notes ?? []), ...notes],
  };
}

function withRuleNotes(options: RunOptions, result: FixOutcome): FixOutcome {
  const notes = emptyRuleNotes({
    selectedRules: options.selectedRules,
    preset: presetOf(options.config),
    recipes: options.recipes ?? allRecipes(),
    result,
  });
  return notes.length === 0 ? result : { ...result, notes: [...(result.notes ?? []), ...notes] };
}

async function fixInTree(options: RunOptions): Promise<FixOutcome> {
  const { repositoryRoot, projectRoot } = options;
  if (!options.dryRun && options.analyzeFixes === undefined) {
    const writer = directWriter(projectRoot);
    return withLoweredBaseline(options, writer, fixOnce(options, writer));
  }
  const journal = createJournal(projectRoot);
  async function run(): Promise<FixOutcome> {
    return withLoweredBaseline(
      options,
      journalWriter(journal),
      await fixNarrowing(options, journal),
    );
  }
  if (!options.dryRun) {
    return await run();
  }
  const { result, recovered, ...plan } = await dryRun({ repositoryRoot, journal, run });
  return { ...result, notes: [...recovered, ...(result.notes ?? [])], dryRun: plan };
}

export async function fixWorkingTree(options: FixOptions): Promise<FixOutcome> {
  const resolved = { ...options, selectedRules: options.selectedRules ?? [] };
  return withRuleNotes(resolved, await fixInTree(resolved));
}
