import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { removeQuietly } from '../../../../shared/values/cleanup/remove-quietly.mts';
import { runTemporaryFolder } from '../../../../shared/processes/run-folder/run-folder.mts';
import { GRADLE_DIRECTORY, readPinnedTools } from '../../catalog/java-build.mts';
import { toolConfigProperties } from '../../adapters/tool-config/tool-config-choices.mts';
import { gradleBudget } from '../../adapters/gradle-wrapper/gradle-budget.mts';
import { gradleWorkerArguments } from '../../adapters/gradle-wrapper/memory/gradle-memory.mts';
import { runGradleStage } from '../../adapters/red-base/gradle-stage.mts';
import { type JavaRunOptions, budgetOf } from '../../adapters/typed/java-run-options.mts';
import { type GradleAnswer, readAnswer } from './read-answer.mts';

export const ANSWER_SCRIPT = path.join(GRADLE_DIRECTORY, 'answer/project-answer.gradle');
const FLAGS = ['--console=plain', '--quiet', '--no-configuration-cache', '--continue'];

type Question = Pick<
  JavaRunOptions,
  'budget' | 'environment' | 'gradle' | 'policy' | 'spawn' | 'warn'
> & {
  readonly tools: Readonly<Record<string, readonly string[]>>;
  /** Whether to leave the test tasks out; the ArchUnit classes run either way. */
  readonly testsSkipped?: boolean;
};

function testArguments(folder: string, projectRoot: string, question: Question): string[] {
  const { policy = {}, testsSkipped = false } = question;
  const request = path.join(folder, 'tests.json');
  const changed = path.join(folder, 'changed-files.json');
  if (policy.changedFiles !== undefined) {
    writeFileSync(changed, JSON.stringify(policy.changedFiles));
  }
  writeFileSync(
    request,
    JSON.stringify({
      jacoco: readPinnedTools()['jacoco'],
      skipped: testsSkipped,
      quick: policy.quick === true,
      mutation: policy.quick !== true && policy['mutationOff'] !== true,
      changedFiles: policy.changedFiles === undefined ? null : changed,
    }),
  );
  return [
    `-Pnitpicker.tests=${request}`,
    ...toolConfigProperties(projectRoot, policy, { directory: path.join(folder, 'tool-config') }),
  ];
}

function answerIn(folder: string, projectRoot: string, question: Question): GradleAnswer {
  const { tools, environment, policy = {}, budget = budgetOf(gradleBudget()) } = question;
  const wanted = path.join(folder, 'wanted-tools.json');
  const answer = path.join(folder, 'answer');
  mkdirSync(answer);
  writeFileSync(wanted, JSON.stringify(tools));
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
      ...gradleWorkerArguments(projectRoot, environment ?? {}),
      '--build-cache',
      `-Pnitpicker.answer=${answer}`,
      `-Pnitpicker.answerTools=${wanted}`,
      ...testArguments(folder, projectRoot, question),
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
  try {
    return answerIn(folder, projectRoot, question);
  } finally {
    removeQuietly(folder);
  }
}
