import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { readAnswer } from './read-answer.mts';
import { answerFiles, answeredModuleFields } from './test-support/gradle-files.mts';

const folderWith = useTempProjects('nitpicker-read-answer-');
const MAIN = { name: 'main', classpath: ['/jars/a.jar'] };

describe('readAnswer', () => {
  it('reads the tools and every module, ordered by file name', () => {
    const answer = readAnswer(
      folderWith(
        answerFiles(
          {
            module_b: answeredModuleFields('/p/b', { name: 'b', sets: [MAIN], buildFile: null }),
            module_a: answeredModuleFields('/p/a', {
              name: 'a',
              sets: [MAIN],
              dependencies: [
                { configuration: 'api', group: 'g', name: 'n', archives: ['/jars/n.jar'] },
              ],
            }),
          },
          { pmd: ['/jars/pmd.jar'] },
        ),
      ),
    );

    expect(answer.tools).toEqual({ pmd: ['/jars/pmd.jar'] });
    expect(answer.modules.map(({ path, buildFile }) => [path, buildFile])).toEqual([
      [':a', '/p/a/build.gradle.kts'],
      [':b', '/p/b/build.gradle'],
    ]);
    expect(answer.modules[0]?.dependencies).toEqual([
      { configuration: 'api', group: 'g', name: 'n', archives: ['/jars/n.jar'] },
    ]);
    expect(answer.modules[0]?.sets[0]?.compiler).toEqual({
      release: '17',
      source: undefined,
      target: undefined,
      encoding: 'UTF-8',
      compilerArgs: ['-parameters'],
      proc: undefined,
      processorPaths: undefined,
      test: undefined,
    });
  });

  it('knows a compile that turned annotation processing off', () => {
    const module = answeredModuleFields('/p', { name: 'p', sets: [] });
    const sets = [{ name: 'main', compiler: { args: ['-proc:none'] } }];
    const answer = readAnswer(folderWith(answerFiles({ root: { ...module, sets } }, {})));

    expect(answer.modules[0]?.sets.map((set) => set.compiler.proc)).toEqual(['none']);
  });

  it('refuses the answer of another version and an answer without a module', () => {
    const other = folderWith(
      answerFiles(
        { root: { ...answeredModuleFields('/p', { name: 'p', sets: [] }), version: 2 } },
        {},
      ),
    );

    expect(() => readAnswer(other)).toThrow("Gradle's answer has version 2, not 1");
    expect(() => readAnswer(folderWith({}))).toThrow(
      'Gradle answered for no Java module: no project applies the java plugin',
    );
  });
});

it('reads what the tests of a full run left, and which module the change leaves alone', () => {
  const task = { name: 'test', results: '/r', execution: '/e.exec' };
  const mutation = {
    tests: ['demo.ATest'],
    classpath: ['/c'],
    jvmArgs: ['-Xmx1g'],
    options: ['--excludedGroups', 'slow'],
    launcher: ['/l.jar'],
    java: '/jdk/bin/java',
  };
  const module = answeredModuleFields('/p/a', {
    name: 'a',
    sets: [MAIN],
    unaffected: true,
    tests: {
      includes: '**/*Arch.class',
      results: ['/r'],
      since: 5,
      tasks: [{ ...task, mutation }, task],
      archunit: ['/arch'],
    },
  });

  const [read] = readAnswer(folderWith(answerFiles({ a: module }, {}))).modules;

  expect([read?.change, read?.tests]).toEqual([
    'unaffected',
    {
      includes: '**/*Arch.class',
      results: ['/r'],
      since: 5,
      tasks: [
        { ...task, mutation },
        { ...task, mutation: undefined },
      ],
      archunit: ['/arch'],
    },
  ]);
});
