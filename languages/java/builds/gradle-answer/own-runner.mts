import { classFiles } from '../class-file/class-file.mts';
import { readPinnedTools } from '../../catalog/java-build.mts';
import { javaFormatterSettings } from '../../adapters/style/java-style.mts';
import type { JavaRunOptions } from '../../adapters/typed/java-run-options.mts';
import type { JavaPolicy } from '../../adapters/typed/java-values.mts';
import { formatTool, hostAsmTool } from '../../maven/maven-tools.mts';
import { toolCoordinates } from '../../maven/programs/tool-coordinates.mts';
import { withoutTestTools } from '../../maven/quick/maven-quick.mts';
import { runnerEnvironment } from '../../maven/parallel/calls/call-environment.config.mts';
import { fieldOf, messageOf } from '../../../../shared/values/readers.mts';
import { isInsideDirectory } from '../../../../shared/paths/contained-path.mts';
import { askGradle } from './ask-gradle.mts';
import type { AnsweredModule, GradleAnswer } from './read-answer.mts';

const RUNNER_VARIABLE = 'NITPICKER_JAVA_RUNNER';

/** Whether this run's checks of a Gradle project start from nitpicker instead of from Gradle tasks. */
export function usesOwnRunner({ policy, environment }: JavaRunOptions): boolean {
  const chosen = (environment ?? runnerEnvironment())[RUNNER_VARIABLE] === 'own';
  return chosen && policy?.quick === true && (policy.preset ?? 'java') === 'java';
}

export function wantedTools(policy: JavaPolicy): Record<string, readonly string[]> {
  const pinned = readPinnedTools();
  const { version } = javaFormatterSettings(policy.conventions);
  const tools = Object.entries(withoutTestTools(toolCoordinates(pinned))).map(
    ([name, { coordinates }]) => ({ name, coordinates }),
  );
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

function sharesSources({ directory, sets }: AnsweredModule): boolean {
  return sets.some(({ sourceRoots }) =>
    sourceRoots.some((root) => !isInsideDirectory(directory, root)),
  );
}

/** What the runner does not check as the Gradle tasks do yet, or undefined when it can check the whole build. */
function uncovered({ modules }: GradleAnswer): string | undefined {
  const other = modules.find(holdsOtherLanguages);
  if (other !== undefined) {
    return `${other.path} holds classes of a language other than Java`;
  }
  const sharing = modules.find(sharesSources);
  return sharing === undefined
    ? undefined
    : `${sharing.path} compiles a source folder outside its own folder`;
}

export function leftToGradle(reason: string): { readonly tool: string; readonly message: string } {
  return {
    tool: 'java',
    message: `The Gradle tasks checked this project, although ${RUNNER_VARIABLE}=own is set: ${reason}`,
  };
}

export type Covered = { readonly answer: GradleAnswer } | { readonly left: string };

/** Gradle's answer, or why the Gradle tasks have to check this project. */
export function coveredAnswer(
  projectRoot: string,
  options: JavaRunOptions,
  ask: typeof askGradle = askGradle,
): Covered {
  try {
    const answer = ask(projectRoot, { ...options, tools: wantedTools(options.policy ?? {}) });
    const left = uncovered(answer);
    return left === undefined ? { answer } : { left };
  } catch (error) {
    if (fieldOf(error, 'timedOut') !== undefined) {
      throw error;
    }
    return { left: messageOf(error) };
  }
}
