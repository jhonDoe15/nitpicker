import { existsSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../../cli.mts';
import { captureOutput } from '../../diff/reporting/test-support/output-capture.mts';
import { useCliFixtures } from '../test-support/cli-harness.mts';
import type { FixtureAnalyzer } from '../test-support/fixture-types.mts';
import { runTasksInProcess } from '../../diff/execution/test-support/in-process-analyzers.mts';
import { fieldOf, listOf, textOf } from '../../../shared/values/readers.mts';

const { createRepository, makeOutputRoot, runCli } = useCliFixtures(nitpickerCli);

const STOPS_WITHOUT_SHARED_FOLDER = [
  "const needed = require('node:path').join(process.argv[1], '..', 'shared', 'versions.txt');",
  "if (!require('node:fs').existsSync(needed)) {",
  "  process.stderr.write(`Could not read script '${needed}' as it does not exist.\\n`);",
  '  process.exit(2);',
  '}',
  'process.stdout.write(\'{"findings":[]}\\n\');',
].join('\n');
const FAILS_TO_COMPILE = [
  "process.stderr.write('src/main/java/Ledger.java:3: error: package ledger.money does not exist\\n');",
  'process.exit(2);',
].join('\n');
const FINDS_NOTHING = 'process.stdout.write(\'{"findings":[]}\\n\');';
const SHARED_FILES = {
  'shared/versions.txt': '1\n',
  'ledger/src/main/java/Ledger.java': 'class Ledger {}\n',
  'ledger/nitpicker.config.json': '{ "preset": "java" }\n',
};

function probe(script: string): FixtureAnalyzer {
  return {
    name: 'checkout-probe',
    version: '1.0.0',
    configurationHash: 'fixture-policy',
    exclusions: [],
    findingExitCodes: [1],
    createInvocation: ({ projectRoot, policyRoot }) => ({
      command: process.execPath,
      args: ['-e', script, projectRoot],
      cwd: policyRoot,
    }),
  };
}

async function snapshotOf(
  files: Readonly<Record<string, string>>,
  script = STOPS_WITHOUT_SHARED_FOLDER,
) {
  const repository = createRepository({ ...SHARED_FILES, ...files });
  const output = captureOutput();
  const sharedFolderSeen: boolean[] = [];
  const exitCode = await runCli({
    arguments_: ['--all', '--output', makeOutputRoot()],
    environment: {},
    currentProjectRoot: path.join(repository.root, 'ledger'),
    snapshotAnalyzers: [probe(script)],
    stdout: output.stdout,
    stderr: output.stderr,
    runTasks: (tasks, ...rest) => {
      const projectRoot = textOf(listOf(fieldOf(fieldOf(tasks[0], 'invocation'), 'args'))[2]);
      sharedFolderSeen.push(existsSync(path.join(projectRoot, '..', 'shared')));
      return runTasksInProcess(tasks, ...rest);
    },
  });
  return { exitCode, sharedFolderSeen, stderr: output.stderrText };
}

describe('the head checkout of an --all snapshot', () => {
  it('runs once more in a full checkout when a tool stops on a path the sparse checkout left out', async () => {
    const { exitCode, sharedFolderSeen, stderr } = await snapshotOf({
      'ledger/settings.gradle': "rootProject.name = 'ledger'\n",
    });

    expect(sharedFolderSeen).toEqual([false, true]);
    expect(stderr).toBe(
      'nitpicker: a tool stopped on a missing path in the sparse head checkout of ledger; ran it again in a full checkout\n',
    );
    expect(exitCode).toBe(0);
  });

  it('keeps the sparse run when no tool misses a path', async () => {
    const { exitCode, sharedFolderSeen, stderr } = await snapshotOf(
      { 'ledger/settings.gradle': "rootProject.name = 'ledger'\n" },
      FINDS_NOTHING,
    );

    expect(sharedFolderSeen).toEqual([false]);
    expect(stderr).toBe('');
    expect(exitCode).toBe(0);
  });

  it('keeps the sparse run when the only missing thing is a package the code does not have', async () => {
    const { exitCode, sharedFolderSeen } = await snapshotOf(
      { 'ledger/settings.gradle': "rootProject.name = 'ledger'\n" },
      FAILS_TO_COMPILE,
    );

    expect(sharedFolderSeen).toEqual([false]);
    expect(exitCode).toBe(2);
  });

  it('checks the head out in full, with a note, when the settings read a file outside the build', async () => {
    const { exitCode, sharedFolderSeen, stderr } = await snapshotOf({
      'ledger/settings.gradle': "apply from: '../shared/versions.gradle'\n",
    });

    expect(sharedFolderSeen).toEqual([true]);
    expect(stderr).toBe(
      'nitpicker: the head checkout of ledger is a full checkout because ledger/settings.gradle reads a path outside ledger\n',
    );
    expect(exitCode).toBe(0);
  });

  it('keeps the full checkout for a project that is not a Gradle build', async () => {
    const { sharedFolderSeen } = await snapshotOf({ 'ledger/pom.xml': '<project/>\n' });

    expect(sharedFolderSeen).toEqual([true]);
  });
});
