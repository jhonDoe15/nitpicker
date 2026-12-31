import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { textOf } from '../../../../shared/values/readers.mts';
import { spawnResult } from '../../adapters/test-support/spawn-result.mts';
import { mergedMutations, runPitTasks } from './pit-tasks.mts';

const projectWith = useTempProjects('nitpicker-pit-tasks-');

function mutation(status: string, line: number, description: string): string {
  return (
    `<mutation detected="true" status="${status}"><mutatedClass>demo.A</mutatedClass>` +
    `<lineNumber>${String(line)}</lineNumber><indexes><index>1</index></indexes>` +
    `<description>${description}</description><killingTest/></mutation>`
  );
}

function report(...mutations: string[]): string {
  return `<?xml version="1.0" encoding="UTF-8"?>\n<mutations>${mutations.join('')}</mutations>`;
}

describe('mergedMutations', () => {
  it('keeps each mutant once, with the best status any test task gave it', () => {
    const merged = mergedMutations([
      report(mutation('NO_COVERAGE', 3, 'first'), mutation('KILLED', 4, 'second')),
      report(mutation('SURVIVED', 3, 'first'), mutation('SURVIVED', 4, 'second')),
    ]);

    expect(merged.match(/status="\w+"/gu)).toEqual(['status="SURVIVED"', 'status="KILLED"']);
  });

  it('ranks a status it does not know, or none, last', () => {
    const merged = mergedMutations([
      report(mutation('NEW_STATUS', 3, 'first'), '<mutation><lineNumber>4</lineNumber></mutation>'),
      report(mutation('KILLED', 3, 'first'), '<mutation><lineNumber>4</lineNumber></mutation>'),
    ]);

    expect(merged.match(/status="\w+"/gu)).toEqual(['status="KILLED"']);
  });

  it('keeps mutants that differ only in their description apart, escaped', () => {
    const merged = mergedMutations([
      report(mutation('KILLED', 3, 'a &lt; b'), mutation('KILLED', 3, 'a &amp; b')),
    ]);

    expect(merged.match(/<description>.*?<\/description>/gu)).toEqual([
      '<description>a &lt; b</description>',
      '<description>a &amp; b</description>',
    ]);
  });
});

function mutatedTokens(root: string, names: readonly string[]): string[][] {
  const calls: string[][] = [];
  const task = (name: string) => ({
    name,
    tests: [`demo.${name}`],
    classpath: name === 'test' ? [path.join(root, 'junit-platform-engine-1.0.jar')] : [],
    jvmArgs: [],
    options: ['--excludedGroups', 'slow'],
    launcher: ['/jars/launcher.jar'],
    java: '/jdks/25/bin/java',
  });
  runPitTasks(
    {
      module: {
        basedir: root,
        outputDirectory: path.join(root, 'classes'),
        testOutputDirectory: path.join(root, 'test-classes'),
        sourceRoots: [],
        testJvmArgs: [],
      },
      reportDir: path.join(root, 'report'),
      tools: { pit: ['/jars/pit.jar'], 'pit-junit5': ['/jars/pit-junit5.jar'] },
      classpaths: { testRuntime: [] },
      configs: undefined,
      isArchunit: () => false,
      spawn: (_java: string, [argumentFile]: readonly string[]) => {
        const tokens = readFileSync(textOf(argumentFile).slice(1), 'utf8').split('\n');
        calls.push(tokens);
        const folder = textOf(tokens[tokens.indexOf('"--reportDir"') + 1]).replaceAll('"', '');
        writeFileSync(path.join(folder, 'mutations.xml'), report(mutation('KILLED', 3, 'only')));
        return spawnResult({ status: 0, stdout: '', stderr: '' });
      },
    },
    names.map(task),
  );
  return calls;
}

describe('runPitTasks', () => {
  it.each([
    [['test'], ['pit/mutations.xml']],
    [
      ['test', 'integrationTest'],
      ['pit/mutations.xml', 'pit/integrationTest/mutations.xml', 'pit/test/mutations.xml'],
    ],
  ])('runs PIT once for each of the test tasks %j', (names, reports) => {
    const root = projectWith({ 'classes/demo/A.class': '' });

    const calls = mutatedTokens(root, names);

    expect(calls.map((tokens) => tokens.includes('"slow"'))).toEqual(names.map(() => true));
    expect(reports.filter((file) => !existsSync(path.join(root, 'report', file)))).toEqual([]);
  });

  it('leaves out another task without tests, and writes a report without mutants', () => {
    const root = projectWith({ 'classes/demo/A.class': '' });

    expect(mutatedTokens(root, [])).toEqual([]);
    expect(readFileSync(path.join(root, 'report/pit/mutations.xml'), 'utf8')).toBe('<mutations/>');
  });
});

it('refuses a test task whose name would leave the report folder', () => {
  const root = projectWith({ 'classes/demo/A.class': '' });

  expect(() => mutatedTokens(root, ['test', '..'])).toThrow('cannot name a report folder');
});
