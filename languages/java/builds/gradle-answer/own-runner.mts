import { classFiles } from '../class-file/class-file.mts';
import { readPinnedTools } from '../../catalog/java-build.mts';
import { javaFormatterSettings } from '../../adapters/style/java-style.mts';
import type { JavaRunOptions } from '../../adapters/typed/java-run-options.mts';
import type { JavaPolicy } from '../../adapters/typed/java-values.mts';
import { formatTool, hostAsmTool } from '../../maven/maven-tools.mts';
import { toolCoordinates } from '../../maven/programs/tool-coordinates.mts';
import { withoutPitTools, withoutTestTools } from '../../maven/quick/maven-quick.mts';
import { isTestsTimeout, timedOutTests } from '../../adapters/red-base/tests-failed.mts';
import { runnerEnvironment } from '../../maven/parallel/calls/call-environment.config.mts';
import { fieldOf, messageOf } from '../../../../shared/values/readers.mts';
import { askGradle } from './ask-gradle.mts';
import type { AnsweredModule, GradleAnswer } from './read-answer.mts';

const RUNNER_VARIABLE = 'NITPICKER_JAVA_RUNNER';

/** Whether this run's checks of a Gradle project start from nitpicker instead of from Gradle tasks. */
export function usesOwnRunner({ policy, environment }: JavaRunOptions): boolean {
  const chosen = (environment ?? runnerEnvironment())[RUNNER_VARIABLE] === 'own';
  return chosen && (policy?.preset ?? 'java') === 'java';
}

export function wantedTools(policy: JavaPolicy): Record<string, readonly string[]> {
  const pinned = readPinnedTools();
  const { version } = javaFormatterSettings(policy.conventions);
  const all = toolCoordinates(pinned);
  const mutationOff = policy['mutationOff'] === true;
  const used =
    policy.quick === true ? withoutTestTools(all) : withoutPitTools(all, { mutationOff });
  const tools = Object.entries(used).map(([name, { coordinates }]) => ({ name, coordinates }));
  return Object.fromEntries(
    [...tools, ...formatTool(policy.javaStyle, pinned, version), ...hostAsmTool(pinned)].map(
      ({ name, coordinates }) => [name, coordinates],
    ),
  );
}

function holdsOtherLanguages({ sets }: AnsweredModule): boolean {
  return sets.some(({ classFolders, classDirectory }) =>
    classFolders.some((folder) => folder !== classDirectory && classFiles(folder).length > 0),
  );
}

function uncovered({ modules }: GradleAnswer, quick: boolean): string | undefined {
  const other = quick ? undefined : modules.find(holdsOtherLanguages);
  if (other !== undefined) {
    return `${other.path} holds classes of a language other than Java, which a full run does not cover yet`;
  }
  const firstIn = new Map(modules.toReversed().map((module) => [module.directory, module]));
  const second = modules.find((module) => firstIn.get(module.directory) !== module);
  return second === undefined ? undefined : `${second.path} shares its folder with another project`;
}

export function leftToGradle(reason: string): { readonly tool: string; readonly message: string } {
  return {
    tool: 'java',
    message: `The Gradle tasks checked this project, although ${RUNNER_VARIABLE}=own is set: ${reason}`,
  };
}

export type Covered =
  | { readonly answer: GradleAnswer; readonly timedOut?: readonly unknown[] }
  | { readonly left: string };

function asked(
  projectRoot: string,
  options: JavaRunOptions,
  ask: typeof askGradle,
): { readonly answer: GradleAnswer; readonly timedOut?: readonly unknown[] } {
  const question = { ...options, tools: wantedTools(options.policy ?? {}) };
  try {
    return { answer: ask(projectRoot, question) };
  } catch (error) {
    if (!isTestsTimeout(error, options.policy)) {
      throw error;
    }
    const answer = ask(projectRoot, { ...question, tests: 'skipped' });
    return { answer, timedOut: [timedOutTests(fieldOf(error, 'timedOut'))] };
  }
}

/** Gradle's answer, or why the Gradle tasks have to check this project. */
export function coveredAnswer(
  projectRoot: string,
  options: JavaRunOptions,
  ask: typeof askGradle = askGradle,
): Covered {
  try {
    const answered = asked(projectRoot, options, ask);
    const left = uncovered(answered.answer, options.policy?.quick === true);
    return left === undefined ? answered : { left };
  } catch (error) {
    if (fieldOf(error, 'timedOut') !== undefined) {
      throw error;
    }
    return { left: messageOf(error) };
  }
}
