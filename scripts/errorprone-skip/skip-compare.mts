import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import {
  argumentFilesToCompile,
  errorProneOnEngine,
  javaHomeOf,
} from '../../languages/java/builds/errorprone/errorprone-engine.mts';
import {
  argumentSetOf,
  levelArguments,
  ownClasses,
} from '../../languages/java/builds/errorprone/engine-arguments.mts';
import { writeInputs } from '../../languages/java/builds/errorprone/engine-inputs.mts';
import { findEngine } from '../../shared/engine/engine-binary.mts';
import { runEngineSync } from '../../shared/engine/engine-run.mts';
import { TOOL_RUN_CEILING_MS } from '../../shared/processes/deadlines.mts';
import {
  argumentFilesIn,
  callAuditIn,
  compareSet,
  optionsOf,
  resultLines,
  succeeded,
  timeFlag,
  type CompareOptions,
  type SetSteps,
  type Timed,
} from './skip-compare-steps.mts';
import { differenceList, setTable, summary, timeOf, type Cost } from './skip-compare-tables.mts';

const GRADLE_ERRORPRONE = path.resolve(
  import.meta.dirname,
  '../../languages/java/gradle/errorprone',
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
const NANOSECONDS_PER_MS = 1_000_000n;

type Environment = Readonly<Record<string, string | undefined>>;

function timed(command: string, args: readonly string[], environment?: Environment): Timed {
  const started = process.hrtime.bigint();
  const run = runEngineSync([timeFlag(process.platform), command, ...args], {
    binary: TIME,
    environment,
    timeoutMs: TOOL_RUN_CEILING_MS,
  });
  const wallMs = Number((process.hrtime.bigint() - started) / NANOSECONDS_PER_MS);
  return { ...run, cost: { wallMs, ...timeOf(run.stderr) } };
}

function engineStep(javaHome: string, environment: Environment): SetSteps['engine'] {
  return (folder, file) => {
    let log = '';
    const costs: Cost[] = [];
    errorProneOnEngine({ reportDir: folder, argumentFiles: [file], javaHome }, environment, {
      log: { write: (text: string) => (log += text) },
      run: (args, { binary, environment: engineEnvironment }) => {
        const run = timed(binary, args, engineEnvironment);
        costs.push(run.cost);
        return run;
      },
    });
    return { log, costs };
  };
}

function auditStep(javaHome: string, environment: Environment): SetSteps['audit'] {
  const binary = findEngine(environment);
  return (folder, original) => {
    const { head, sources } = argumentSetOf(readFileSync(original, 'utf8'));
    const own = ownClasses(head);
    if (binary === undefined || own.length === 0 || sources.length === 0) {
      return undefined;
    }
    const base = path.join(folder, 'audit');
    const { listed, lookup, modules, modulePath } = writeInputs(base, head, sources);
    const classes = `${base}.own-classes.txt`;
    writeFileSync(classes, own.join('\n'));
    const report = `${base}.json`;
    const args = [
      ...['--files', listed, '--classpath', lookup],
      ...(modulePath.length === 0 ? [] : ['--module-path', modules]),
      ...levelArguments(head),
      ...['--jdk', javaHome, '--audit-calls', classes, '--out', report],
    ];
    succeeded(
      runEngineSync(args, { binary, environment, timeoutMs: TOOL_RUN_CEILING_MS }),
      `call audit of ${original}`,
    );
    return callAuditIn(report);
  };
}

function setSteps(
  { java, tools }: CompareOptions,
  { javaHome, classes }: { readonly javaHome: string; readonly classes: string },
  environment: Environment,
): SetSteps {
  const checks = path.join(GRADLE_ERRORPRONE, 'checks.json');
  return {
    errorProne: (report, files) =>
      succeeded(
        timed(java, [
          ...JVM_FLAGS,
          `-Dnitpicker.errorprone.toolPath=${tools}`,
          '-cp',
          classes,
          'ErrorProneReport',
          report,
          checks,
          ...files,
        ]),
        `Error Prone on ${files.join(' ')}`,
      ).cost,
    engine: engineStep(javaHome, environment),
    toCompile: argumentFilesToCompile,
    audit: auditStep(javaHome, environment),
  };
}

function main(argv: readonly string[], environment: Environment): void {
  const options = optionsOf(argv, environment['JAVA_HOME']);
  const javaHome = javaHomeOf(options.java);
  const classes = path.join(options.work, 'report-classes');
  mkdirSync(classes, { recursive: true });
  const report = path.join(GRADLE_ERRORPRONE, 'ErrorProneReport.java');
  succeeded(
    runEngineSync(['-d', classes, report], {
      binary: path.join(javaHome, 'bin', 'javac'),
      timeoutMs: TOOL_RUN_CEILING_MS,
    }),
    'javac',
  );
  const steps = setSteps(options, { javaHome, classes }, environment);
  const results = options.entries
    .flatMap(argumentFilesIn)
    .map((original, index) => compareSet(steps, original, path.join(options.work, String(index))));
  writeFileSync(options.results, resultLines(options.project, results));
  process.stdout.write(
    `${setTable(results)}\n\n${summary(options.project, results)}\n\n${differenceList(results)}\n`,
  );
}

main(process.argv.slice(2), process.env);
