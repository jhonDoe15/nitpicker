import { copyFileSync, mkdirSync, readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { ENGINE_REPORT } from '../../languages/java/builds/errorprone/engine-diagnostics.mts';
import type { EngineRun } from '../../shared/engine/engine-run.mts';
import { readJson } from '../../shared/hygiene/files/known-files.mts';
import { fieldOf, listOf } from '../../shared/values/readers.mts';
import {
  type CallAudit,
  compareFindings,
  inSequence,
  outcomeOf,
  type Cost,
  type Finding,
  type SetResult,
} from './skip-compare-tables.mts';

export type Timed = EngineRun & { readonly cost: Cost };

export type CompareOptions = {
  readonly java: string;
  readonly work: string;
  readonly results: string;
  readonly tools: string;
  readonly project: string;
  readonly entries: readonly string[];
};

/** What comparing one source set runs: Error Prone on a report, the engine step, and the files it leaves. */
export type SetSteps = {
  readonly errorProne: (report: string, files: readonly string[]) => Cost;
  readonly engine: (
    folder: string,
    file: string,
  ) => { readonly log: string; readonly costs: readonly Cost[] };
  readonly toCompile: (files: readonly string[]) => string[];
  /** The engine's call audit on the source set, when it has class files of its own; not part of the plan's cost. */
  readonly audit?: ((folder: string, file: string) => CallAudit | undefined) | undefined;
};

const USAGE =
  'usage: skip-compare.mts --java <java> --work <dir> [--json <results.jsonl>] ' +
  '[--tools <Error Prone class path>] <project> <args file or folder>...';
const STDERR_TAIL = 4000;
const ARGUMENTS_FILE = '.args';

function takeOption(args: string[], name: string): string | undefined {
  const at = args.indexOf(name);
  if (at === -1) {
    return undefined;
  }
  const [, value] = args.splice(at, 2);
  return value;
}

/**
 * The options of a run from its command line: `--java` defaults to the `java` of JAVA_HOME and `--json`, the
 * JSON Lines file with one row per source set, to `results.jsonl` in the work folder. `--tools` is the class path of
 * Error Prone and its plugins, which arguments files a Gradle build writes leave out; it defaults to none.
 */
export function optionsOf(argv: readonly string[], javaHome: string | undefined): CompareOptions {
  const args = [...argv];
  const java = takeOption(args, '--java') ?? path.join(javaHome ?? '', 'bin', 'java');
  const work = takeOption(args, '--work');
  const json = takeOption(args, '--json');
  const tools = takeOption(args, '--tools') ?? '';
  const [project, ...entries] = args;
  if (work === undefined || project === undefined || entries.length === 0) {
    throw new Error(USAGE);
  }
  return { java, work, results: json ?? path.join(work, 'results.jsonl'), tools, project, entries };
}

/** The flag that makes `/usr/bin/time` print CPU time and peak memory: `-l` on macOS, `-v` on Linux. */
export function timeFlag(platform: string): string {
  return platform === 'darwin' ? '-l' : '-v';
}

/** The run itself when it exited with 0; otherwise an error naming the step with the end of its stderr. */
export function succeeded<Run extends EngineRun>(run: Run, step: string): Run {
  if (run.status !== 0) {
    throw new Error(`${step} failed: ${run.stderr.slice(-STDERR_TAIL)}`);
  }
  return run;
}

/** The arguments files an entry names: the entry itself, or the `.args` files of a folder in name order. */
export function argumentFilesIn(entry: string): string[] {
  return statSync(entry).isDirectory()
    ? readdirSync(entry)
        .filter((name) => name.endsWith(ARGUMENTS_FILE))
        .toSorted()
        .map((name) => path.join(entry, name))
    : [entry];
}

function findingOf(row: unknown): Finding {
  return {
    file: String(fieldOf(row, 'file')),
    line: Number(fieldOf(row, 'line')),
    column: Number(fieldOf(row, 'column')),
    message: String(fieldOf(row, 'message')),
  };
}

/** The findings of an Error Prone or engine report; a report that was not written holds none. */
export function findingsIn(report: string): Finding[] {
  return listOf(readJson(report).value).map(findingOf);
}

const DIFFERS = 'differs:';

/** The counts of an engine report written with `--audit-calls` and its rows for calls that resolve differently. */
export function callAuditIn(report: string): CallAudit {
  const { value } = readJson(report);
  const counts = fieldOf(value, 'callAudit');
  function count(name: string): number {
    return Number(fieldOf(counts, name) ?? 0);
  }
  return {
    compared: count('compared'),
    matched: count('matched'),
    differ: count('differ'),
    unresolved: count('unresolved'),
    unmatched: count('unmatched'),
    differing: listOf(fieldOf(value, 'findings'))
      .map(findingOf)
      .filter(({ message }) => message.startsWith(DIFFERS)),
  };
}

/**
 * Runs one source set whole and as planned, from a copy of its arguments file in its own folder, and compares the
 * findings and costs of both. The call audit, when there is one, runs on the original file after the engine step.
 */
export function compareSet(steps: SetSteps, original: string, folder: string): SetResult {
  mkdirSync(folder, { recursive: true });
  const name = path.basename(original, ARGUMENTS_FILE);
  const wholeReport = path.join(folder, 'whole.json');
  const whole = steps.errorProne(wholeReport, [original]);
  const file = path.join(folder, `${name}${ARGUMENTS_FILE}`);
  copyFileSync(original, file);
  const engine = steps.engine(folder, file);
  const audit = steps.audit?.(folder, original);
  const plannedReport = path.join(folder, 'planned.json');
  const left = steps.toCompile([file]);
  const rest = left.length === 0 ? [] : [steps.errorProne(plannedReport, left)];
  const planned = [...findingsIn(path.join(folder, ENGINE_REPORT)), ...findingsIn(plannedReport)];
  return {
    name,
    outcome: outcomeOf(engine.log),
    ...compareFindings(findingsIn(wholeReport), planned),
    whole,
    planned: inSequence([...engine.costs, ...rest]),
    ...(audit === undefined ? {} : { audit }),
  };
}

/** One JSON line per source set, each with the project it belongs to. */
export function resultLines(project: string, results: readonly SetResult[]): string {
  return results.map((result) => `${JSON.stringify({ project, ...result })}\n`).join('');
}
