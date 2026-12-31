import { readFileSync } from 'node:fs';
import path from 'node:path';
import { expect, it } from 'vitest';
import { fieldOf, parseJson, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { writeTree } from './test-support/write-tree.mts';
import { ANSWER_SCRIPT, askGradle } from './ask-gradle.mts';
import { answerFiles, answeredModuleFields } from './test-support/gradle-files.mts';

const projectWith = useTempProjects('nitpicker-ask-gradle-');

function valueOf(args: readonly string[], property: string): string {
  const start = `-Dnitpicker.${property}=`;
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

it('asks again without the configuration cache when the cache refuses the question', () => {
  const root = projectWith({
    'settings.gradle': '',
    'gradle.properties': 'org.gradle.configuration-cache=true\n',
  });
  const flags: string[][] = [];
  const notes: string[] = [];

  askGradle(root, {
    gradle: 'gradle',
    policy: { quick: true },
    environment: { GRADLE_USER_HOME: path.join(root, 'home') },
    tools: {},
    warn: { write: (text) => notes.push(text) },
    spawn: (_command, _args, options) => {
      const args = textsOf(fieldOf(parseJson(textOf(fieldOf(options, 'input'))), 'args'));
      flags.push(args.filter((argument) => argument.endsWith('configuration-cache')));
      const refused = args.includes('--configuration-cache');
      if (!refused) {
        const module = answeredModuleFields(root, { name: 'p', sets: [{ name: 'main' }] });
        writeTree(valueOf(args, 'answer'), answerFiles({ root: module }, {}));
      }
      const stderr = refused ? 'See the report at build/reports/configuration-cache/x.html' : '';
      const status = refused ? 1 : 0;
      return { status: 0, stdout: JSON.stringify({ status, stdout: '', stderr }), stderr: '' };
    },
  });

  expect(flags).toEqual([['--configuration-cache'], ['--no-configuration-cache']]);
  expect(notes.join('')).toContain('asked without it');
});
