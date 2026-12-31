import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../diff/git/test-support/git-repository.mts';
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

function project(files: number): ProjectRow {
  const names = Array.from({ length: files }, (_, index) => `src/f${String(index)}.ts`);
  return row(git.createGitRepository(Object.fromEntries(names.map((name) => [name, '']))).root);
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

  it('gives a project more CPUs the more files it has', () => {
    const rows = [project(1), project(101), project(501)];
    const capacity = capacityOf(rows, monorepoCli(), CPUS);

    expect([capacity.slots, rows.map((entry) => capacity.weightOf(entry))]).toEqual([
      CPUS,
      [1, 2, 4],
    ]);
    expect(capacity.weightOf(row('unknown'))).toBe(CPUS);
  });

  it.each([
    { cpus: 4, files: [501, 501, 1], weights: [3, 3, 1] },
    { cpus: 4, files: [501, 1, 1], weights: [3, 1, 1] },
    { cpus: 4, files: [501, 101, 1], weights: [3, 2, 1] },
    { cpus: 3, files: [501, 1], weights: [2, 1] },
    { cpus: 5, files: [501, 1], weights: [4, 1] },
  ])('leaves room for a small project beside $files on $cpus CPUs', ({ cpus, files, weights }) => {
    const rows = files.map((count) => project(count));
    const capacity = capacityOf(rows, monorepoCli(), cpus);

    expect([capacity.slots, rows.map((entry) => capacity.weightOf(entry))]).toEqual([
      cpus,
      weights,
    ]);
  });

  it.each([
    { cpus: 1, files: [1, 1] },
    { cpus: 2, files: [501, 1] },
    { cpus: 4, files: [501, 101] },
  ])('runs $files one at a time on $cpus CPUs', ({ cpus, files }) => {
    const rows = files.map((count) => project(count));

    expect(capacityOf(rows, monorepoCli(), cpus).slots).toBe(1);
  });

  it('runs one at a time when no two projects fit on the CPUs together', () => {
    const rows = [project(101), project(101)];
    const capacity = capacityOf(rows, monorepoCli(), 3);

    expect([capacity.slots, rows.map((entry) => capacity.weightOf(entry))]).toEqual([1, [1, 1]]);
  });
});

function checks(rows: readonly ProjectRow[], cpus: number, jobs?: number) {
  const cli = jobs === undefined ? monorepoCli() : monorepoCli({ jobs });
  return packageChecksOf(rows, capacityOf(rows, cli, cpus), cli, cpus);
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
