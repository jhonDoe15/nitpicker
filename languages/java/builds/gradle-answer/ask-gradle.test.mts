import { readFileSync } from 'node:fs';
import path from 'node:path';
import { expect, it } from 'vitest';
import type { JavaPolicy } from '../../adapters/typed/java-values.mts';
import { fieldOf, parseJson, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { writeTree } from './test-support/write-tree.mts';
import { ANSWER_SCRIPT, askGradle } from './ask-gradle.mts';
import { answerFiles, answeredModuleFields } from './test-support/gradle-files.mts';

const projectWith = useTempProjects('nitpicker-ask-gradle-');

function valueOf(args: readonly string[], property: string): string {
  const start = `-Pnitpicker.${property}=`;
  return args.find((argument) => argument.startsWith(start))?.slice(start.length) ?? '';
}

it('asks Gradle one question, naming the tools it wants, and reads the answer', () => {
  const root = projectWith({ 'settings.gradle': '' });
  const calls: { args: string[]; wanted: unknown }[] = [];

  const answer = askGradle(root, {
    gradle: 'gradle',
    policy: { quick: true },
    tools: { pmd: ['g:pmd:1'] },
    spawn: (_command, _args, options) => {
      const args = textsOf(fieldOf(parseJson(textOf(fieldOf(options, 'input'))), 'args'));
      calls.push({
        args,
        wanted: parseJson(readFileSync(valueOf(args, 'answerTools'), 'utf8')),
      });
      writeTree(
        valueOf(args, 'answer'),
        answerFiles(
          { root: answeredModuleFields(root, { name: 'p', sets: [{ name: 'main' }] }) },
          { pmd: ['/jars/pmd.jar'] },
        ),
      );
      return {
        status: 0,
        stdout: JSON.stringify({ status: 0, stdout: '', stderr: '' }),
        stderr: '',
      };
    },
  });

  expect(answer.tools).toEqual({ pmd: ['/jars/pmd.jar'] });
  expect(answer.modules.map((module) => module.directory)).toEqual([root]);
  expect(calls.map(({ args, wanted }) => [wanted, args.slice(args.indexOf('-I'))])).toEqual([
    [{ pmd: ['g:pmd:1'] }, ['-I', path.normalize(ANSWER_SCRIPT), 'nitpickerAnswer']],
  ]);
});

it.each<[string, JavaPolicy, Record<string, boolean>]>([
  ['a quick run', { quick: true }, { quick: true, mutation: false, changedFiles: false }],
  [
    'a full run',
    { changedFiles: ['a.java'] },
    { quick: false, mutation: true, changedFiles: true },
  ],
  ['mutation off', { mutationOff: true }, { quick: false, mutation: false, changedFiles: false }],
])('says what the tests of %s need', (_name, policy, expected) => {
  const root = projectWith({ 'settings.gradle': '' });
  let request: unknown;
  let passed: string[] = [];

  askGradle(root, {
    gradle: 'gradle',
    policy,
    tools: {},
    spawn: (_command, _args, options) => {
      const args = textsOf(fieldOf(parseJson(textOf(fieldOf(options, 'input'))), 'args'));
      passed = args;
      request = parseJson(readFileSync(valueOf(args, 'tests'), 'utf8'));
      writeTree(
        valueOf(args, 'answer'),
        answerFiles(
          { root: answeredModuleFields(root, { name: 'p', sets: [{ name: 'main' }] }) },
          {},
        ),
      );
      return {
        status: 0,
        stdout: JSON.stringify({ status: 0, stdout: '', stderr: '' }),
        stderr: '',
      };
    },
  });

  expect({
    quick: fieldOf(request, 'quick'),
    mutation: fieldOf(request, 'mutation'),
    changedFiles: passed.some((argument) => argument.startsWith('-Pnitpicker.changedFiles=')),
  }).toEqual(expected);
});
