import {
  existsSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { writeLines } from '../../../../shared/filesystem.mts';
import type {
  EngineEnvironment,
  EngineHooks,
  EngineLog,
  EngineRun,
} from '../../../../shared/engine/engine-run.mts';
import { runSteps, type EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import { NO_ENGINE_REASON } from '../../../../shared/engine/notices/engine-notices.mts';
import { runTemporaryFolder } from '../../../../shared/processes/run-folder/run-folder.mts';
import {
  fieldOf,
  messageOf,
  optionalText,
  textOf,
  textsOf,
} from '../../../../shared/values/readers.mts';
import { JAVA_FORMATTERS } from '../../adapters/style/jvm-formatters.mts';

export type JavaFormatPlan = {
  readonly style: string;
  readonly version: string | undefined;
  readonly flags: readonly string[];
  readonly java: string;
  readonly files: readonly string[];
  readonly task: 'check' | 'replace';
  readonly timeoutMs?: number | undefined;
};
/** The files that are not formatted, and the files that the formatter itself has to judge. */
export type JavaFormatAnswer = {
  readonly unformatted: readonly string[];
  readonly left: readonly string[];
  /** Why the engine gave no answer. */
  readonly reason?: string;
};

const ENGINE_FORMATTER = path.join(import.meta.dirname, 'engine-formatter.json');
const OLDEST_JDK = 21;
const LINE_BREAK = /[\r\n]/u;
const JDK_FEATURE = /^JAVA_VERSION="(?:1\.)?(?<feature>\d+)/mu;

function jdkFeature(java: string): number | undefined {
  if (!existsSync(java)) {
    return undefined;
  }
  const release = path.join(path.dirname(path.dirname(realpathSync(java))), 'release');
  const feature = existsSync(release)
    ? JDK_FEATURE.exec(readFileSync(release, 'utf8'))?.groups?.['feature']
    : undefined;
  return feature === undefined ? undefined : Number(feature);
}

function leftToFormatter(
  { files, style }: JavaFormatPlan,
  reason: string,
  log: EngineLog | undefined,
): JavaFormatAnswer {
  const formatter = textOf(fieldOf(JAVA_FORMATTERS[style], 'tool'));
  log?.write(`nitpicker: the engine did not check the Java format, ${formatter} does: ${reason}\n`);
  return { unformatted: [], left: files, reason };
}

function linesOf(file: string): string[] {
  return readFileSync(file, 'utf8')
    .split(LINE_BREAK)
    .filter((line) => line !== '');
}

type PortedPlan = JavaFormatPlan & { readonly version: string };
type Lists = { readonly files: string; readonly out: string; readonly left: string };

function argumentsOf(
  { style, version, flags, task }: PortedPlan,
  jdk: number | undefined,
  lists: Lists,
): string[] {
  return [
    'java-format',
    ...['--files', lists.files],
    ...['--out', lists.out],
    ...['--left', lists.left],
    ...['--formatter-version', version],
    ...(jdk === undefined ? [] : ['--formatter-jdk', String(jdk)]),
    ...textsOf(fieldOf(JAVA_FORMATTERS[style], 'flags')),
    ...flags,
    ...(task === 'replace' ? ['--replace'] : []),
  ];
}

function* engineAnswer(
  plan: PortedPlan,
  { binary, environment }: { readonly binary: string; readonly environment: EngineEnvironment },
  jdk: number | undefined,
): EngineSteps<JavaFormatAnswer | string> {
  const scratch = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-java-format-'));
  const lists = {
    files: path.join(scratch, 'files.txt'),
    out: path.join(scratch, 'unformatted.txt'),
    left: path.join(scratch, 'left.txt'),
  };
  try {
    writeLines(lists.files, plan.files, (file) => file);
    const { status, stderr }: EngineRun = yield {
      argumentList: argumentsOf(plan, jdk, lists),
      binary,
      environment,
      timeoutMs: plan.timeoutMs,
    };
    if (status !== 0) {
      return stderr.trim() === '' ? `exit status ${String(status)}` : stderr.trim();
    }
    return { unformatted: linesOf(lists.out), left: linesOf(lists.left) };
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

function isPorted(plan: JavaFormatPlan, jdk: number | undefined): plan is PortedPlan {
  const { style, version, files } = plan;
  const ported: unknown = JSON.parse(readFileSync(ENGINE_FORMATTER, 'utf8'));
  return (
    version !== undefined &&
    textsOf(fieldOf(fieldOf(ported, 'versions'), style)).includes(version) &&
    (jdk === undefined || jdk >= OLDEST_JDK) &&
    !files.some((file) => LINE_BREAK.test(file))
  );
}

function* javaFormatSteps(
  plan: JavaFormatPlan,
  environment: EngineEnvironment,
  log: EngineLog | undefined,
): EngineSteps<JavaFormatAnswer> {
  try {
    const jdk = jdkFeature(plan.java);
    if (!isPorted(plan, jdk)) {
      return { unformatted: [], left: plan.files };
    }
    const binary = findEngine(environment);
    if (binary === undefined) {
      return leftToFormatter(plan, NO_ENGINE_REASON, log);
    }
    const answer = yield* engineAnswer(plan, { binary, environment }, jdk);
    return typeof answer === 'string' ? leftToFormatter(plan, answer, log) : answer;
  } catch (error) {
    return leftToFormatter(plan, messageOf(error), log);
  }
}

export function javaFormatOnEngine(
  plan: JavaFormatPlan,
  environment: EngineEnvironment,
  { run, log }: EngineHooks = {},
): JavaFormatAnswer {
  return runSteps(javaFormatSteps(plan, environment, log), run);
}

/** The engine's part of a Gradle project's format check, with its answer in the plan's `answer` file. */
export function writeJavaFormatAnswer(
  plan: unknown,
  environment: EngineEnvironment,
  hooks: EngineHooks = {},
): void {
  const answer = javaFormatOnEngine(
    {
      style: textOf(fieldOf(plan, 'style')),
      version: optionalText(fieldOf(plan, 'version')),
      flags: textsOf(fieldOf(plan, 'flags')),
      java: textOf(fieldOf(plan, 'java')),
      files: textsOf(fieldOf(plan, 'files')),
      task: 'check',
    },
    environment,
    hooks,
  );
  writeFileSync(textOf(fieldOf(plan, 'answer')), JSON.stringify(answer));
}
