import { existsSync, readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useSelfSignalsSwallowed } from '../../execution/test-support/signals/self-signals.mts';
import { finishSnapshotResume, resumedAnalyzerRun, snapshotResume } from './snapshot-resume.mts';
import { scriptAnalyzer as analyzer } from '../../execution/test-support/analyzer-task.mts';
import { createDirectoryStore } from '../cache-stores.mts';
import { createResumeCache } from './resume-cache.mts';
import { useGitFixtures } from '../../git/test-support/git-repository.mts';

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
  const resume = createResumeCache({
    cacheStore: { ...createDirectoryStore(cacheDirectory), directory: cacheDirectory },
    kind: 'snapshot',
    projectRelativePath: '.',
    treeKey: 'snapshot-tree:1',
    analyzers,
    configOverrides: [],
    headPolicy: {},
  });
  return await resumedAnalyzerRun(
    resume === undefined ? undefined : { ...resume, report: (line: string) => lines.push(line) },
    {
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
    },
  );
}

describe('an --all run after an unfinished one', () => {
  it('reports what finished, then resumes it and runs only the rest', async () => {
    const root = fixtures.temporaryRoot('nitpicker-snapshot-resume-');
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

describe('snapshotResume and finishSnapshotResume', () => {
  function requestIn(
    repository: { readonly root: string; readonly baseSha: string },
    overrides: Partial<Parameters<typeof snapshotResume>[0]> = {},
  ): Parameters<typeof snapshotResume>[0] {
    return {
      options: { cache: true },
      currentProjectRoot: repository.root,
      environment: { NITPICKER_CACHE_DIR: fixtures.temporaryRoot('nitpicker-snap-cache-') },
      repositoryRoot: repository.root,
      relativeProjectPath: '',
      headSha: repository.baseSha,
      capturedSha: repository.baseSha,
      headPolicy: {},
      scope: undefined,
      analyzers: [analyzer('fast', 'process.stdout.write(\'{"findings":[]}\')')],
      stderr: { write: () => undefined },
      ...overrides,
    };
  }

  function runRequestFor(root: string, analyzers: readonly unknown[]) {
    return {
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
    };
  }

  it('returns a persistent cache for quick runs and keeps it on finish', async () => {
    const repository = fixtures.createGitRepository({ 'a.ts': 'export const a = 1;\n' });
    const progressLines: string[] = [];
    const stderrLines: string[] = [];
    const cacheDirectory = fixtures.temporaryRoot('nitpicker-snap-quick-cache-');
    const fast = analyzer(
      'fast',
      `process.stdout.write(${JSON.stringify(JSON.stringify({ findings: [FINDING] }))});`,
    );
    const request = requestIn(repository, {
      environment: { NITPICKER_CACHE_DIR: cacheDirectory },
      relativeProjectPath: 'packages/app',
      quick: { skipped: ['coverage'], message: 'Quick' },
      analyzers: [fast],
      stderr: { write: (line: string) => stderrLines.push(line) },
      progress: { write: (line: string) => progressLines.push(line) },
    });
    const first = snapshotResume(request);
    const runRequest = runRequestFor(repository.root, [fast]);

    await resumedAnalyzerRun(first, runRequest);
    finishSnapshotResume(first, []);
    const second = await resumedAnalyzerRun(snapshotResume(request), runRequest);

    expect(first?.kind).toBe('persistent');
    expect(second.reports.get('fast')?.findings).toEqual([FINDING]);
    expect(stderrLines).toEqual([]);
    expect(progressLines).toEqual([
      `nitpicker: head 1 analyzer cached (${cacheDirectory}; use --no-cache to rerun)\n`,
    ]);
    expect(readdirSync(cacheDirectory).some((name) => name.endsWith('.json'))).toBe(true);
  });

  it('uses a temporary resume cache for full runs (including quick: false) and clears it on finish', () => {
    const repository = fixtures.createGitRepository({ 'a.ts': 'export const a = 1;\n' });
    const cacheDirectory = fixtures.temporaryRoot('nitpicker-snap-full-cache-');
    const full = snapshotResume(
      requestIn(repository, {
        environment: { NITPICKER_CACHE_DIR: cacheDirectory },
        quick: false,
      }),
    );
    const resumeDir = full?.directory ?? '';
    const fast = analyzer('fast', 'process.stdout.write(\'{"findings":[]}\')');
    full?.cache.write(fast, { findings: [FINDING] });

    expect(full?.kind).toBe('resume');
    expect(existsSync(resumeDir)).toBe(true);

    finishSnapshotResume(full, []);

    expect(existsSync(resumeDir)).toBe(false);
    finishSnapshotResume(undefined, []);
  });

  it('keys change-history by headSha and sparse checkouts apart from full checkouts', () => {
    const repository = fixtures.createGitRepository({ 'a.ts': 'export const a = 1;\n' });
    const cacheDirectory = fixtures.temporaryRoot('nitpicker-snap-history-cache-');
    const fast = analyzer('fast', 'process.stdout.write(\'{"findings":[]}\')');
    const history = analyzer('change-history', 'process.stdout.write(\'{"findings":[]}\')');
    const base = {
      environment: { NITPICKER_CACHE_DIR: cacheDirectory },
      quick: { skipped: [], message: 'Quick' },
      analyzers: [fast, history],
    };
    const commitA = snapshotResume(requestIn(repository, { ...base, headSha: 'commit-a' }));
    const commitB = snapshotResume(requestIn(repository, { ...base, headSha: 'commit-b' }));
    const sparse = snapshotResume(
      requestIn(repository, { ...base, headSha: 'commit-a', sparse: true }),
    );
    commitA?.cache.write(fast, { findings: [FINDING] });
    commitA?.cache.write(history, { findings: [FINDING] });

    expect(commitB?.cache.read(fast)?.findings).toEqual([FINDING]);
    expect(commitB?.cache.read(history)).toBeUndefined();
    expect(commitA?.cache.checkpointOf?.(history)?.key).not.toBe(
      commitB?.cache.checkpointOf?.(history)?.key,
    );
    expect(commitA?.cache.recover?.(history)?.findings).toEqual([FINDING]);
    expect(sparse?.cache.read(fast)).toBeUndefined();
  });

  it('handles disabled cache and remote-only cache stores', async () => {
    const repository = fixtures.createGitRepository({ 'a.ts': 'export const a = 1;\n' });
    const blocked = path.join(fixtures.temporaryRoot('nitpicker-snap-blocked-'), 'file');
    writeFileSync(blocked, 'not a directory');
    const stderrLines: string[] = [];
    const remoteEnv = {
      NITPICKER_CACHE_DIR: blocked,
      NITPICKER_CACHE_URL: 'https://cache.example.test',
    };
    const fast = analyzer('fast', 'process.stdout.write(\'{"findings":[]}\')');
    const history = analyzer('change-history', 'process.stdout.write(\'{"findings":[]}\')');

    const disabled = snapshotResume(requestIn(repository, { options: { cache: false } }));
    const remoteFull = snapshotResume(
      requestIn(repository, {
        environment: remoteEnv,
        stderr: { write: (line: string) => stderrLines.push(line) },
      }),
    );
    const remoteQuick = snapshotResume(
      requestIn(repository, {
        environment: remoteEnv,
        quick: { skipped: [], message: 'Quick' },
        analyzers: [fast, history],
        stderr: { write: (line: string) => stderrLines.push(line) },
      }),
    );
    const remoteLines: string[] = [];
    const hitReport = { findings: [FINDING] };
    await resumedAnalyzerRun(
      {
        kind: 'persistent',
        cache: { read: () => hitReport, write: () => false },
        directory: undefined,
        report: (line: string) => remoteLines.push(line),
      },
      runRequestFor(repository.root, [fast]),
    );

    expect(disabled).toBeUndefined();
    expect(remoteFull).toBeUndefined();
    expect(remoteQuick?.kind).toBe('persistent');
    expect(remoteQuick?.directory).toBeUndefined();
    expect(remoteQuick?.cache.checkpointOf).toBeUndefined();
    expect(stderrLines.length).toBeGreaterThan(0);
    expect(remoteLines).toEqual([
      'nitpicker: head 1 analyzer cached (remote cache; use --no-cache to rerun)\n',
    ]);

    const direct = await resumedAnalyzerRun(undefined, runRequestFor(repository.root, [fast]));
    expect(direct.reports.get('fast')?.findings).toEqual([]);
  });
});
