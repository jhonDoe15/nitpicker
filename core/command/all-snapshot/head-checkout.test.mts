import { existsSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../../cli.mts';
import { captureOutput } from '../../diff/reporting/test-support/output-capture.mts';
import { useCliFixtures } from '../test-support/cli-harness.mts';
import type { FixtureAnalyzer } from '../test-support/fixture-types.mts';
import { runTasksInProcess } from '../../diff/execution/test-support/in-process-analyzers.mts';
import { fieldOf, listOf, textOf } from '../../../shared/values/readers.mts';
import { addTemporaryWorktree } from '../../diff/git/repository/worktree.mts';
import type { QualitySnapshot } from '../../snapshot/run-snapshot.mts';
import { headReport } from './head-checkout.mts';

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
const MISSING_LINE = 'Could not read script gradle/absent.gradle as it does not exist.';
const ALWAYS_MISSING = `process.stderr.write('${MISSING_LINE}\\n'); process.exit(2);`;
const LEDGER_SETTINGS = { 'ledger/settings.gradle': "rootProject.name = 'ledger'\n" };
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
    const { exitCode, sharedFolderSeen, stderr } = await snapshotOf(LEDGER_SETTINGS);

    expect(sharedFolderSeen).toEqual([false, true]);
    expect(stderr).toBe(
      'nitpicker: a tool stopped on a missing path in the sparse head checkout of ledger; ran it again in a full checkout\n',
    );
    expect(exitCode).toBe(0);
  });

  it('keeps the sparse run when no tool misses a path', async () => {
    const { exitCode, sharedFolderSeen, stderr } = await snapshotOf(LEDGER_SETTINGS, FINDS_NOTHING);

    expect(sharedFolderSeen).toEqual([false]);
    expect(stderr).toBe('');
    expect(exitCode).toBe(0);
  });

  it('keeps the sparse run when the only missing thing is a package the code does not have', async () => {
    const { exitCode, sharedFolderSeen } = await snapshotOf(LEDGER_SETTINGS, FAILS_TO_COMPILE);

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

  it('keeps the full checkout, and runs once, for a folder with a settings file built with Maven', async () => {
    const { sharedFolderSeen, stderr } = await snapshotOf(
      { ...LEDGER_SETTINGS, 'ledger/pom.xml': '<project/>\n', 'ledger/mvnw': '' },
      ALWAYS_MISSING,
    );

    expect(sharedFolderSeen).toEqual([true]);
    expect(stderr).toBe('');
  });

  it('keeps the full checkout for a Gradle-shaped folder whose configured preset is not java', async () => {
    const { sharedFolderSeen } = await snapshotOf({
      ...LEDGER_SETTINGS,
      'ledger/gradlew': '',
      'ledger/nitpicker.config.json': '{ "preset": "typescript" }\n',
    });

    expect(sharedFolderSeen).toEqual([true]);
  });

  it('keeps the full checkout for a Gradle-shaped folder configured to build with Maven', async () => {
    const { sharedFolderSeen } = await snapshotOf({
      ...LEDGER_SETTINGS,
      'ledger/pom.xml': '<project/>\n',
      'ledger/gradlew': '',
      'ledger/nitpicker.config.json': '{ "preset": "java", "java": { "buildTool": "maven" } }\n',
    });

    expect(sharedFolderSeen).toEqual([true]);
  });

  it('does not reuse sparse-checkout cache entries when --all --quick retries in a full checkout', async () => {
    const repository = createRepository({ ...SHARED_FILES, ...LEDGER_SETTINGS });
    const cacheDirectory = path.join(makeOutputRoot(), 'cache');
    const output = captureOutput();
    const siblingRuns: boolean[] = [];
    const siblingProbe: FixtureAnalyzer = {
      ...probe(FINDS_NOTHING),
      name: 'sibling-probe',
    };
    const exitCode = await runCli({
      arguments_: ['--all', '--quick', '--output', makeOutputRoot()],
      environment: { NITPICKER_CACHE_DIR: cacheDirectory },
      currentProjectRoot: path.join(repository.root, 'ledger'),
      snapshotAnalyzers: [probe(STOPS_WITHOUT_SHARED_FOLDER), siblingProbe],
      stdout: output.stdout,
      stderr: output.stderr,
      runTasks: (tasks, ...rest) => {
        for (const task of tasks) {
          if (fieldOf(task, 'name') === 'sibling-probe') {
            const projectRoot = textOf(listOf(fieldOf(fieldOf(task, 'invocation'), 'args'))[2]);
            siblingRuns.push(existsSync(path.join(projectRoot, '..', 'shared')));
          }
        }
        return runTasksInProcess(tasks, ...rest);
      },
    });

    expect(exitCode).toBe(0);
    expect(siblingRuns).toEqual([false, true]);
  });
});

function stoppedReport(messages: readonly string[]): QualitySnapshot {
  return {
    summary: {
      tools: [],
      exclusions: [],
      elapsedMs: 0,
      overallStatus: 'pass',
      enforceableFindings: 0,
    },
    findings: [],
    toolErrors: messages.map((message) => ({ tool: 'checkout-probe', message })),
    notes: [],
  };
}

async function sharedHeadRuns(cone: readonly string[]) {
  const repository = createRepository({ ...SHARED_FILES, ...LEDGER_SETTINGS });
  const { baseSha: commitSha } = repository;
  const shared = addTemporaryWorktree(repository.root, { commitSha, directoryName: 'head', cone });
  const runs: { readonly shared: boolean; readonly sharedFolder: boolean }[] = [];
  const warnings: string[] = [];
  await headReport(
    {
      repositoryRoot: repository.root,
      relativeProjectPath: 'ledger',
      snapshot: { commitSha, directoryName: 'head', warn: (message) => warnings.push(message) },
      sharedHead: { root: shared.worktreeRoot, commitSha, lockPath: shared.temporaryRoot },
      build: { preset: 'java', buildTool: undefined },
    },
    (root, head) => {
      runs.push({
        shared: head !== undefined,
        sharedFolder: existsSync(path.join(root, 'shared')),
      });
      return Promise.resolve(stoppedReport(runs.length === 1 ? [MISSING_LINE] : []));
    },
  );
  shared.remove();
  return { runs, warnings };
}

describe('the shared head checkout of an --all snapshot', () => {
  it('runs a sharer once more in its own full checkout when a tool misses a path in the sparse head', async () => {
    expect(await sharedHeadRuns(['ledger'])).toEqual({
      runs: [
        { shared: true, sharedFolder: false },
        { shared: false, sharedFolder: true },
      ],
      warnings: [
        'a tool stopped on a missing path in the sparse head checkout of ledger; ran it again in a full checkout',
      ],
    });
  });

  it('keeps the one run in a full shared head even when a tool misses a path', async () => {
    expect(await sharedHeadRuns([])).toEqual({
      runs: [{ shared: true, sharedFolder: true }],
      warnings: [],
    });
  });
});
