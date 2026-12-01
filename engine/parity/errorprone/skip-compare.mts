// Runs every source set of a built project two ways, from the same Error Prone arguments files: whole Error Prone as
// the runner does today, and the plan (the engine step, then Error Prone on what it leaves). Prints per source set the
// outcome with its reason, the findings same / missed / extra, and wall time, CPU time and peak memory of both sides,
// then the project's summary.
// Usage: node engine/parity/errorprone/skip-compare.mts --java <jdk 21 or newer java> --work <empty dir> [--json <out>]
//          <project name> <arguments file or folder of .args files>...
// The arguments files are the ones a build's Error Prone step writes (`<report dir>/errorprone/*.args`); keep them
// together with the project's build output, whose class folders they name. NITPICKER_ENGINE names the engine binary.
// CPU time and memory come from /usr/bin/time (-l on macOS, -v on Linux).
import { spawnSync } from 'node:child_process';
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import {
  errorProneOnEngine,
  javaHomeOf,
} from '../../../languages/java/builds/errorprone/errorprone-engine.mts';
import { ENGINE_REPORT } from '../../../languages/java/builds/errorprone/engine-diagnostics.mts';
import { argumentFilesToCompile } from '../../../languages/java/builds/errorprone/errorprone-engine.mts';
import type { EngineRun } from '../../../shared/engine/engine-run.mts';
import {
  compareFindings,
  differenceList,
  inSequence,
  outcomeOf,
  setTable,
  summary,
  timeOf,
  type Cost,
  type Finding,
  type SetResult,
} from './skip-compare-tables.mts';

const GRADLE_ERRORPRONE = path.resolve(
  import.meta.dirname,
  '../../../languages/java/gradle/errorprone',
);
const COMPILER_PACKAGES = [
  'api',
  'file',
  'main',
  'model',
  'parser',
  'processing',
  'tree',
  'util',
  'code',
  'comp',
];
const JVM_FLAGS = [
  ...COMPILER_PACKAGES.map(
    (name) => `--add-exports=jdk.compiler/com.sun.tools.javac.${name}=ALL-UNNAMED`,
  ),
  ...['code', 'comp'].map(
    (name) => `--add-opens=jdk.compiler/com.sun.tools.javac.${name}=ALL-UNNAMED`,
  ),
];
const TIME = '/usr/bin/time';
const NANOSECONDS = 1_000_000n;

type Timed = EngineRun & { readonly cost: Cost };

function timed(command: string, args: readonly string[], environment?: NodeJS.ProcessEnv): Timed {
  const flag = process.platform === 'darwin' ? '-l' : '-v';
  const started = process.hrtime.bigint();
  const result = spawnSync(TIME, [flag, command, ...args], {
    encoding: 'utf8',
    maxBuffer: 1 << 30,
    ...(environment === undefined ? {} : { env: environment }),
  });
  const wallMs = Number((process.hrtime.bigint() - started) / NANOSECONDS);
  return {
    status: result.status ?? undefined,
    stdout: result.stdout,
    stderr: result.stderr,
    cost: { wallMs, ...timeOf(result.stderr) },
  };
}

function takeOption(args: string[], name: string): string | undefined {
  const at = args.indexOf(name);
  if (at === -1) {
    return undefined;
  }
  const [, value] = args.splice(at, 2);
  return value;
}

function argumentFilesIn(entry: string): string[] {
  return statSync(entry).isDirectory()
    ? readdirSync(entry)
        .filter((name) => name.endsWith('.args'))
        .toSorted()
        .map((name) => path.join(entry, name))
    : [entry];
}

function findingsOf(report: string): Finding[] {
  const rows: unknown = existsSync(report) ? JSON.parse(readFileSync(report, 'utf8')) : [];
  return (Array.isArray(rows) ? rows : []).map((row: Record<string, unknown>) => ({
    file: String(row['file']),
    line: Number(row['line']),
    column: Number(row['column']),
    message: String(row['message']),
  }));
}

type Runner = { readonly java: string; readonly classes: string; readonly checks: string };

function reportRun(runner: Runner, report: string, files: readonly string[]): Timed {
  const result = timed(runner.java, [
    ...JVM_FLAGS,
    ...['-cp', runner.classes, 'ErrorProneReport', report, runner.checks, ...files],
  ]);
  if (result.status !== 0) {
    throw new Error(`Error Prone failed on ${files.join(' ')}: ${result.stderr.slice(0, 2000)}`);
  }
  return result;
}

function compareSet(runner: Runner, javaHome: string, original: string, folder: string): SetResult {
  mkdirSync(folder, { recursive: true });
  const name = path.basename(original, '.args');
  const wholeReport = path.join(folder, 'whole.json');
  const whole = reportRun(runner, wholeReport, [original]);
  const file = path.join(folder, `${name}.args`);
  copyFileSync(original, file);
  const steps: Cost[] = [];
  let log = '';
  errorProneOnEngine({ reportDir: folder, argumentFiles: [file], javaHome }, process.env, {
    log: { write: (text: string) => (log += text) },
    run: (args, { binary, environment }) => {
      const run = timed(binary, args, { ...environment });
      steps.push(run.cost);
      return run;
    },
  });
  const left = argumentFilesToCompile([file]);
  const plannedReport = path.join(folder, 'planned.json');
  if (left.length > 0) {
    steps.push(reportRun(runner, plannedReport, left).cost);
  }
  const engineFindings = findingsOf(path.join(folder, ENGINE_REPORT));
  const compared = compareFindings(findingsOf(wholeReport), [
    ...engineFindings,
    ...findingsOf(plannedReport),
  ]);
  return {
    name,
    outcome: outcomeOf(log),
    ...compared,
    whole: whole.cost,
    planned: inSequence(steps),
  };
}

function main(): void {
  const args = process.argv.slice(2);
  const java =
    takeOption(args, '--java') ?? path.join(process.env['JAVA_HOME'] ?? '', 'bin', 'java');
  const work = takeOption(args, '--work');
  const json = takeOption(args, '--json');
  const [project, ...entries] = args;
  if (work === undefined || project === undefined || entries.length === 0) {
    throw new Error(
      'usage: skip-compare.mts --java <java> --work <dir> [--json <out>] <project> <args file or folder>...',
    );
  }
  const javaHome = javaHomeOf(java);
  const classes = path.join(work, 'report-classes');
  mkdirSync(classes, { recursive: true });
  const compiled = spawnSync(
    path.join(javaHome, 'bin', 'javac'),
    ['-d', classes, path.join(GRADLE_ERRORPRONE, 'ErrorProneReport.java')],
    { encoding: 'utf8' },
  );
  if (compiled.status !== 0) {
    throw new Error(compiled.stderr);
  }
  const runner = { java, classes, checks: path.join(GRADLE_ERRORPRONE, 'checks.json') };
  const results = entries
    .flatMap(argumentFilesIn)
    .map((original, index) =>
      compareSet(runner, javaHome, original, path.join(work, String(index))),
    );
  if (json !== undefined) {
    writeFileSync(json, `${JSON.stringify({ project, results }, null, 2)}\n`);
  }
  process.stdout.write(
    `${setTable(results)}\n\n${summary(project, results)}\n\n${differenceList(results)}\n`,
  );
}

main();
