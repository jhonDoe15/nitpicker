import { describe, expect, it } from 'vitest';
import { setImmediate } from 'node:timers/promises';
import { useGitFixtures } from '../../../diff/git/test-support/git-repository.mts';
import { createWeightedSemaphore } from '../../../diff/execution/capacity.mts';
import { capacityOf, packageChecksOf } from './capacity.mts';
import { monorepoCli } from '../test-support/monorepo-cli.mts';
import type { ProjectRow } from '../../project-types.mts';

const git = useGitFixtures();
const CPUS = 16;

function row(absolute: string, selected = true): ProjectRow {
  return {
    project: {
      path: absolute,
      folder: absolute,
      absolute,
      repoPath: absolute,
      overlay: undefined,
      preset: 'typescript',
      sharedFiles: [],
    },
    selection: { path: absolute, selected },
  };
}

function project(files: number, preset = 'typescript'): ProjectRow {
  const names = Array.from({ length: files }, (_, index) => `src/f${String(index)}.ts`);
  const entry = row(
    git.createGitRepository(Object.fromEntries(names.map((name) => [name, '']))).root,
  );
  return { ...entry, project: { ...entry.project, preset } };
}

describe('how many projects run at once', () => {
  it('runs one at a time when only one is selected', () => {
    const rows = [row('a'), row('b', false)];
    const capacity = capacityOf(rows, monorepoCli(), CPUS);

    expect([capacity.slots, rows.map((entry) => capacity.weightOf(entry))]).toEqual([1, [1, 1]]);
  });

  it('runs one at a time when the analyzers run in this process', () => {
    const cli = { ...monorepoCli({ jobs: 2 }), analyzers: [] };

    expect([
      capacityOf([row('a'), row('b')], cli, CPUS).slots,
      capacityOf([row('a'), row('b')], { ...cli, projectWorker: 'w.mjs' }, CPUS).slots,
    ]).toEqual([1, 2]);
  });

  it('takes the requested jobs, at most one per selected project', () => {
    const rows = [row('a'), row('b'), row('c')];

    expect([2, 9, 0].map((jobs) => capacityOf(rows, monorepoCli({ jobs }), CPUS).slots)).toEqual([
      2, 3, 1,
    ]);
  });

  it('gives other presets more CPUs the more files they have', () => {
    const rows = [project(1, 'java'), project(101, 'java'), project(501, 'java')];
    const capacity = capacityOf(rows, monorepoCli(), CPUS);

    expect([capacity.slots, rows.map((entry) => capacity.weightOf(entry))]).toEqual([
      CPUS,
      [1, 2, 4],
    ]);
    expect(capacity.weightOf(row('unknown'))).toBe(CPUS);
  });

  it('runs one at a time when no two projects fit on the CPUs together', () => {
    const rows = [project(101), project(101)];
    const capacity = capacityOf(rows, monorepoCli(), 3);

    expect([capacity.slots, rows.map((entry) => capacity.weightOf(entry))]).toEqual([1, [1, 1]]);
  });

  it.each(['typescript', 'javascript'])(
    'admits two large %s packages on four cores and makes the third wait',
    async (preset) => {
      const rows = [project(501, preset), project(501, preset), project(501, preset)];
      const capacity = capacityOf(rows, monorepoCli(), 4);
      const semaphore = createWeightedSemaphore(capacity.slots);
      const releases: (() => void)[] = [];
      const started: number[] = [];
      const pending = rows.map(async (entry, index) => {
        const release = await semaphore.acquire(capacity.weightOf(entry));
        releases.push(release);
        started.push(index);
        return release;
      });

      try {
        await setImmediate();
        expect(started).toEqual([0, 1]);
        releases[0]?.();
        await setImmediate();
        expect(started).toEqual([0, 1, 2]);
      } finally {
        for (const request of pending) {
          (await request)();
        }
      }
    },
  );

  it('preserves the small script package weight and the weights of other presets', () => {
    const rows = [project(100), project(101), project(501, 'javascript'), project(501, 'rust')];
    const capacity = capacityOf(rows, monorepoCli(), CPUS);

    expect(rows.map((entry) => capacity.weightOf(entry))).toEqual([1, 2, 2, 4]);
  });

  it('keeps large Java and Rust projects sequential on four cores', () => {
    const rows = [project(501, 'java'), project(501, 'rust')];

    expect(capacityOf(rows, monorepoCli(), 4).slots).toBe(1);
  });

  it('fits a large script package beside a large Java project only when both weights fit', () => {
    const rows = [project(501), project(501, 'java')];

    expect([4, 6].map((cpus) => capacityOf(rows, monorepoCli(), cpus).slots)).toEqual([1, 6]);
  });

  it('lets an explicit job count override the large package weights', () => {
    const rows = [project(501), project(501, 'javascript')];
    const capacity = capacityOf(rows, monorepoCli({ jobs: 1 }), 4);

    expect([capacity.slots, rows.map((entry) => capacity.weightOf(entry))]).toEqual([1, [1, 1]]);
  });
});

function checks(rows: readonly ProjectRow[], cpus: number, jobs?: number) {
  const cli = jobs === undefined ? monorepoCli() : monorepoCli({ jobs });
  return packageChecksOf(rows, { capacity: capacityOf(rows, cli, cpus), cli }, cpus);
}

it('counts selected TypeScript and JavaScript projects for the shared package checks', () => {
  const small = Array.from({ length: 12 }, (_, index) => row(String(index)));
  const other = row('service');
  const script = row('web-js');
  const mixed = [
    ...small,
    row('ignored', false),
    { ...other, project: { ...other.project, preset: 'java' as const } },
  ];
  expect(checks(mixed, CPUS, 2)).toBe('local');
  expect(checks([...small, row('more')], CPUS, 2)).toBe('parallel');
  expect(
    checks(
      [...small, { ...script, project: { ...script.project, preset: 'javascript' as const } }],
      CPUS,
      2,
    ),
  ).toBe('parallel');
});

it.each([undefined, 4])(
  'sizes the shared pool at the file and CPU boundaries with jobs %s',
  (jobs) => {
    const small = project(100);
    const packages = Array.from({ length: 13 }, () => ({ ...small }));
    expect(checks(packages, 2, jobs)).toBe('single');
    expect(checks(packages, 3, jobs)).toBe('parallel');
    expect(checks([...packages, project(101)], 2, jobs)).toBe('parallel');
  },
);
