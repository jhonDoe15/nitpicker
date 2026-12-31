import { mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import path from 'node:path';
import { removeQuietly } from '../../../../shared/values/cleanup/remove-quietly.mts';
import { runTemporaryFolder } from '../../../../shared/processes/run-folder/run-folder.mts';
import { GRADLE_DIRECTORY } from '../../catalog/java-build.mts';
import { gradleBudget } from '../../adapters/gradle-wrapper/gradle-budget.mts';
import { gradleWorkerArguments } from '../../adapters/gradle-wrapper/memory/gradle-memory.mts';
import { runGradleStage } from '../../adapters/red-base/gradle-stage.mts';
import { type JavaRunOptions, budgetOf } from '../../adapters/typed/java-run-options.mts';
import { runnerEnvironment } from '../../maven/parallel/calls/call-environment.config.mts';
import {
  cacheFlags,
  refusedByCache,
  stableFile,
  usesConfigurationCache,
} from './cache/configuration-cache.mts';
import { type GradleAnswer, readAnswer } from './read-answer.mts';

export const ANSWER_SCRIPT = path.join(GRADLE_DIRECTORY, 'answer/project-answer.gradle');
const FLAGS = ['--console=plain', '--quiet', '--continue'];

type Question = Pick<
  JavaRunOptions,
  'budget' | 'environment' | 'gradle' | 'policy' | 'spawn' | 'warn'
> & {
  readonly tools: Readonly<Record<string, readonly string[]>>;
};

function answerIn(
  folder: string,
  projectRoot: string,
  question: Question,
  cached: boolean,
): GradleAnswer {
  const { tools, environment, policy = {}, budget = budgetOf(gradleBudget()) } = question;
  const wanted = stableFile(JSON.stringify(tools));
  const answer = path.join(folder, 'answer');
  rmSync(answer, { recursive: true, force: true });
  mkdirSync(answer);
  runGradleStage({
    gradle: question.gradle,
    spawn: question.spawn,
    environment,
    policy,
    budget,
    projectRoot,
    reportBase: folder,
    since: Date.now(),
    checkTests: false,
    warn: question.warn,
    args: [
      ...FLAGS,
      ...cacheFlags(cached),
      ...gradleWorkerArguments(projectRoot, environment ?? {}),
      '--build-cache',
      `-Dnitpicker.answer=${answer}`,
      `-Dnitpicker.answerTools=${wanted}`,
      '-I',
      ANSWER_SCRIPT,
      'nitpickerAnswer',
    ],
  });
  return readAnswer(answer);
}

/** Asks Gradle once what nitpicker needs to know about the project's Java modules, building them where needed. */
export function askGradle(projectRoot: string, question: Question): GradleAnswer {
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-gradle-answer-'));
  const cached = usesConfigurationCache(projectRoot, question.environment ?? runnerEnvironment());
  try {
    return answerIn(folder, projectRoot, question, cached);
  } catch (error) {
    if (!cached || !refusedByCache(error)) {
      throw error;
    }
    question.warn?.write(
      "Gradle's configuration cache refused the question, so it is asked without it.\n",
    );
    return answerIn(folder, projectRoot, question, false);
  } finally {
    removeQuietly(folder);
  }
}
