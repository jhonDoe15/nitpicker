import path from 'node:path';
import { mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { useGitFixtures } from '../diff/git/test-support/git-repository.mts';
import {
  fakeGradle,
  runTasksWithFakeGradle,
} from '../command/java/test-support/java-cli-harness.mts';
import { cacheKey } from '../diff/cache/findings-cache.mts';
import { baseSetupResolver } from '../command/policy-review/base-setup.mts';
import { runCli } from '../cli.mts';
import { fieldOf, listOf } from '../../shared/values/readers.mts';
import { loadLanguages } from '../languages/language-table.mts';
import { conventionStyle, measuredConventions } from './definitions.mts';

await loadLanguages(['java', 'python', 'go']);

const { createGitRepository } = useGitFixtures();

const fourSpaces = 'package demo;\n\npublic final class A {\n    private int a;\n}\n';
const outputs: string[] = [];
let previousGradle: string | undefined;

beforeEach(() => {
  previousGradle = process.env['NITPICKER_GRADLE'];
  process.env['NITPICKER_GRADLE'] = fakeGradle;
});

afterEach(() => {
  if (previousGradle === undefined) {
    delete process.env['NITPICKER_GRADLE'];
  } else {
    process.env['NITPICKER_GRADLE'] = previousGradle;
  }
  for (const root of outputs.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('conventions in a run', () => {
  it('prints what a Java comparison follows', async () => {
    const { root } = createGitRepository({
      'nitpicker.config.json': '{ "preset": "java" }\n',
      'build.gradle': "plugins { id 'java' }\n",
      'src/main/java/demo/A.java': fourSpaces,
    });
    const reports = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-conventions-out-')));
    outputs.push(reports);
    let out = '';

    const exitCode = await runCli({
      arguments_: ['--base', 'main', '--output', reports],
      environment: { NO_COLOR: '1' },
      currentProjectRoot: root,
      stdout: { write: (value) => (out += value) },
      stderr: { write: () => undefined },
      progress: { write: () => undefined },
      runTasks: runTasksWithFakeGradle,
    });

    expect(exitCode, out).toBe(0);
    expect(out).toContain(
      "Following this project's conventions:\n" +
        '  Java formatter: no Java formatter runs (from the Java files: no formatter is declared and the vote is not clear (no file votes; a formatter needs 75% of at least 10); pin "conventions.java.formatter" to "google" or "palantir" to check one)\n' +
        '  Java indentation: 4 spaces (used by 1 of 1 measured files)\n' +
        '  Java line length: 120 columns (from nitpicker\'s default with no formatter: no clear width in 1 measured files; pin "conventions.java.lineLength" to change it)\n',
    );
  });

  it('reports a config error before measuring anything', async () => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-conventions-no-git-')));
    outputs.push(root);
    writeFileSync(
      path.join(root, 'nitpicker.config.json'),
      '{ "preset": "java", "disable": ["nope"] }\n',
    );
    writeFileSync(path.join(root, 'build.gradle'), '');
    let errors = '';

    const exitCode = await runCli({
      arguments_: [],
      environment: {},
      currentProjectRoot: root,
      stdout: { write: () => undefined },
      stderr: { write: (value) => (errors += value) },
      progress: { write: () => undefined },
      runTasks: runTasksWithFakeGradle,
    });

    expect(exitCode).toBe(2);
    expect(errors).toBe(
      `nitpicker failed: nitpicker.config.json: "disable" names unknown analyzers: nope. Known analyzers: java, mutation, repository-hygiene\n`,
    );
  });

  it('gives the base the head conventions when the base has its own config', () => {
    const { root } = createGitRepository({ 'nitpicker.config.json': '{ "preset": "java" }\n' });
    const resolve = baseSetupResolver(
      { environment: {}, injectedAnalyzers: [], options: {}, stderr: { write: () => undefined } },
      { preset: 'java', exclude: ['build/**'] },
      { conventions: { 'java.indentation': '4' } },
    );

    const setup = resolve({
      baseProjectRoot: root,
      liveProjectRoot: root,
      analyzers: [],
    });

    expect(fieldOf(fieldOf(setup, 'headPolicy'), 'conventions')).toEqual({
      'java.indentation': '4',
    });
  });

  it('applies a base config that disables an analyzer of the injected set', () => {
    const { root } = createGitRepository({
      'nitpicker.config.json': '{ "preset": "java", "disable": ["second"] }\n',
    });
    const warnings: string[] = [];
    const analyzer = (name: string) => ({ name, version: '1', configurationHash: name });
    const resolve = baseSetupResolver(
      {
        environment: {},
        injectedAnalyzers: [analyzer('first'), analyzer('second')],
        options: {},
        stderr: { write: (text: string) => warnings.push(text) },
      },
      { preset: 'java' },
      {},
    );

    const setup = resolve({
      baseProjectRoot: root,
      liveProjectRoot: root,
      analyzers: [analyzer('first')],
    });

    expect(warnings).toEqual([]);
    expect(listOf(fieldOf(setup, 'analyzers')).map((entry) => fieldOf(entry, 'name'))).toEqual([
      'first',
    ]);
  });

  it('keys cached findings by the conventions followed', () => {
    const key = (conventions: Record<string, string>) =>
      cacheKey({
        mergeBaseSha: 'a'.repeat(40),
        projectRelativePath: '.',
        analyzer: { name: 'java', version: '1', configurationHash: 'h' },
        headPolicy: { exclude: [], conventions },
      });

    expect(key({ 'java.indentation': '2' })).not.toBe(key({ 'java.indentation': '4' }));
  });
});

describe('conventions of a preset whose language has none', () => {
  it('measures nothing and adds no style for Go', () => {
    const style = conventionStyle('go', {
      config: { preset: 'go' },
      projectRoot: '/repo',
      headPolicy: undefined,
      source: { paths: () => [], readMany: () => new Map() },
      configRoot: () => ({ path: '/repo', snapshot: 'head', dispose: () => {}, notes: [] }),
    });

    expect({
      measured: measuredConventions('go'),
      unused: style.unused,
      summary: style.summary,
    }).toEqual({
      measured: [],
      unused: {},
      summary: undefined,
    });
  });
});
