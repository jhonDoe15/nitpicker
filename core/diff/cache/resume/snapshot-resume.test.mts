import { existsSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useSelfSignalsSwallowed } from '../../execution/test-support/signals/self-signals.mts';
import { snapshotResume, resumedAnalyzerRun } from './snapshot-resume.mts';
import { scriptAnalyzer as analyzer } from '../../execution/test-support/analyzer-task.mts';
import { useGitFixtures } from '../../git/test-support/git-repository.mts';
import { runGit } from '../../git/repository/command.mts';
import { writeFiles } from '../../git/test-support/fixture-files.mts';

const fixtures = useGitFixtures();

useSelfSignalsSwallowed();
const FINDING = {
  tool: 'fast',
  rule: 'r',
  path: 'a.ts',
  identity: 'i',
  message: 'm',
  classification: 'enforceable',
};

function stoppingOnce(resumeRoot: string, stopped: string): string {
  return [
    "const { existsSync, readdirSync, writeFileSync } = require('node:fs');",
    `if (existsSync(${JSON.stringify(stopped)})) { process.stdout.write('{"findings":[]}'); }`,
    'else var timer = setInterval(() => {',
    `  const saved = existsSync(${JSON.stringify(resumeRoot)}) &&`,
    `    readdirSync(${JSON.stringify(resumeRoot)}, { recursive: true }).some((file) => String(file).endsWith('.json'));`,
    `  if (saved) { writeFileSync(${JSON.stringify(stopped)}, ''); process.kill(process.ppid, 'SIGTERM'); clearInterval(timer); }`,
    '}, 20);',
  ].join('\n');
}

async function snapshotRun(root: string, lines: string[]) {
  const cacheDirectory = path.join(root, 'cache');
  const analyzers = [
    analyzer(
      'fast',
      `process.stdout.write(${JSON.stringify(JSON.stringify({ findings: [FINDING] }))});`,
    ),
    analyzer(
      'stopping',
      stoppingOnce(path.join(cacheDirectory, 'resume'), path.join(root, 'stopped')),
    ),
  ];
  const resume = snapshotResume({
    options: { cache: true },
    currentProjectRoot: root,
    repositoryRoot: root,
    relativeProjectPath: '.',
    capturedSha: 'HEAD',
    environment: { NITPICKER_CACHE_DIR: cacheDirectory },
    analyzers,
    quick: undefined,
    scope: undefined,
    configOverrides: [],
    headPolicy: {},
    stderr: { write: (line) => lines.push(line) },
  });
  return await resumedAnalyzerRun(resume, {
    analyzers,
    projectRoot: root,
    policyRoot: root,
    toolRoot: root,
    snapshot: 'head',
    baselineRoot: undefined,
    baselineMovesFile: undefined,
    liveProjectRoot: root,
    headPolicyFile: undefined,
    mutationScope: undefined,
    logRoot: undefined,
    runTasks: undefined,
  });
}

describe('an --all run after an unfinished one', () => {
  it('reports what finished, then resumes it and runs only the rest', async () => {
    const { root } = fixtures.createGitRepository({});
    const lines: string[] = [];

    const stopped = await snapshotRun(root, lines);
    const resumed = await snapshotRun(root, lines);

    expect(stopped.reports.get('fast')?.findings).toEqual([FINDING]);
    expect(stopped.toolErrors.map((error) => error.tool)).toEqual(['analyzer-scheduler']);
    expect(lines).toEqual([
      expect.stringMatching(/^nitpicker: head: 1 analyzer resumed from an unfinished run \(/u),
    ]);
    expect(resumed.reports.get('fast')?.findings).toEqual([FINDING]);
    expect(resumed.reports.get('stopping')?.findings).toEqual([]);
    expect(resumed.toolErrors).toEqual([]);
    expect(existsSync(path.join(root, 'cache', 'resume'))).toBe(true);

    const whole = await snapshotRun(root, lines);

    expect([...whole.reports.keys()].toSorted()).toEqual(['fast', 'stopping']);
    expect(whole.skipped).toEqual(new Map());
    expect(readdirSync(path.join(root, 'cache', 'resume'))).toHaveLength(1);
  });
});

describe('quick snapshot cache keys', () => {
  it('keeps configuration and head policy changes apart on the same tree', () => {
    const { root } = fixtures.createGitRepository({});
    const fast = analyzer('fast', '');
    const request = {
      options: { cache: true },
      currentProjectRoot: root,
      repositoryRoot: root,
      relativeProjectPath: '.',
      capturedSha: 'HEAD',
      environment: { NITPICKER_CACHE_DIR: path.join(root, 'cache') },
      analyzers: [fast],
      quick: {},
      scope: undefined,
      configOverrides: [],
      headPolicy: {},
      stderr: process.stderr,
    };
    const report = { findings: [FINDING] };
    expect(snapshotResume(request)?.cache.write(fast, report)).toBe(true);
    expect(snapshotResume(request)?.cache.read(fast)?.findings).toEqual([FINDING]);

    const configured = snapshotResume({ ...request, configOverrides: ['strict: true'] });
    const excluded = snapshotResume({ ...request, headPolicy: { exclude: ['a.ts'] } });
    expect(configured?.cache.read(fast)).toBeUndefined();
    expect(excluded?.cache.read(fast)).toBeUndefined();
  });
});

function quickRequest(root: string, headPolicy: unknown = {}) {
  return {
    options: { cache: true },
    currentProjectRoot: path.join(root, 'app'),
    repositoryRoot: root,
    relativeProjectPath: 'app',
    capturedSha: 'HEAD',
    environment: { NITPICKER_CACHE_DIR: path.join(root, 'cache') },
    analyzers: [analyzer('fast', '')],
    quick: {},
    scope: undefined,
    configOverrides: [],
    headPolicy,
    stderr: process.stderr,
  };
}

function cachedAfter(root: string, change: () => unknown, headPolicy?: unknown): unknown {
  const fast = analyzer('fast', '');
  snapshotResume(quickRequest(root, headPolicy))?.cache.write(fast, { findings: [FINDING] });
  change();
  return snapshotResume(quickRequest(root, headPolicy))?.cache.read(fast)?.findings;
}

describe('a quick snapshot on an unchanged tree', () => {
  it.each([
    'node_modules/dep/package.json',
    'node_modules/@scope/dep/package.json',
    'app/node_modules/.modules.yaml',
    'app/.venv/lib/python3.12/site-packages/dep.pth',
  ])('runs again after %s is installed', (installed) => {
    const { root } = fixtures.createGitRepository({ 'app/a.ts': '' });

    const found = cachedAfter(root, () => {
      writeFiles(root, { [installed]: '{}' });
    });

    expect(found).toBeUndefined();
  });

  it('keeps its findings when nothing was installed', () => {
    const { root } = fixtures.createGitRepository({ 'app/a.ts': '' });

    expect(cachedAfter(root, () => {})).toEqual([FINDING]);
  });

  it('runs again after a new commit only when co-change reads the log', () => {
    const { root } = fixtures.createGitRepository({ 'app/a.ts': '', '.gitignore': 'cache/' });
    const committed = () => runGit(root, ['commit', '-q', '--allow-empty', '-m', 'same tree']);

    expect(cachedAfter(root, committed)).toEqual([FINDING]);
    expect(cachedAfter(root, committed, { history: { coChange: true } })).toBeUndefined();
  });
});
