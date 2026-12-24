import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { durationFile } from './duration-profile.mts';
import { type MeasuredModule, mergeDurations } from './record-durations.mts';
import {
  assignShards,
  createDurationSequencer,
  heaviestFirst,
  readDurations,
} from './sequencer.mts';

const files = ['a.test.mjs', 'b.test.mjs', 'c.test.mjs', 'd.test.mjs', 'e.test.mjs', 'f.test.mjs'];
const durations = new Map([
  ['a.test.mjs', 90],
  ['b.test.mjs', 60],
  ['c.test.mjs', 40],
  ['d.test.mjs', 20],
]);

afterEach(() => vi.unstubAllEnvs());

describe('enabled end-to-end timing profiles', () => {
  it.each([
    [{}, 'durations.json'],
    [{ NITPICKER_JAVA_E2E: '0', NITPICKER_KOTLIN_E2E: '0' }, 'durations.json'],
    [{ NITPICKER_JAVA_E2E: '1' }, 'java-e2e.json'],
    [{ NITPICKER_KOTLIN_E2E: '1' }, 'kotlin-e2e.json'],
    [{ NITPICKER_PYTHON_E2E: '1' }, 'python-e2e.json'],
    [{ NITPICKER_PYTHON_E2E: '0' }, 'durations.json'],
    [{ NITPICKER_GO_E2E: '1' }, 'go-e2e.json'],
    [{ NITPICKER_RUST_E2E: '1' }, 'rust-e2e.json'],
  ])('selects the timing file for %j', (environment, expected) => {
    expect(path.basename(durationFile(environment))).toBe(expected);
  });

  it.each([
    ['JAVA', 'KOTLIN'],
    ['JAVA', 'PYTHON'],
    ['KOTLIN', 'PYTHON'],
    ['PYTHON', 'GO'],
    ['GO', 'RUST'],
  ])(
    'rejects simultaneous %s and %s profiles instead of using the wrong weights',
    (first, second) => {
      expect(() =>
        durationFile({ [`NITPICKER_${first}_E2E`]: '1', [`NITPICKER_${second}_E2E`]: '1' }),
      ).toThrow('Record or run one language end-to-end suite at a time.');
    },
  );

  it.each(['JAVA', 'KOTLIN', 'PYTHON', 'GO'])(
    'loads %s weights without changing the ordinary profile',
    (language) => {
      vi.stubEnv('NITPICKER_JAVA_E2E', undefined);
      vi.stubEnv('NITPICKER_KOTLIN_E2E', undefined);
      vi.stubEnv('NITPICKER_PYTHON_E2E', undefined);
      vi.stubEnv('NITPICKER_GO_E2E', undefined);
      const ordinary = readDurations(durationFile(process.env));
      vi.stubEnv(`NITPICKER_${language}_E2E`, '1');
      const enabled = readDurations(durationFile(process.env));
      expect(enabled).toEqual(readDurations(durationFile({ [`NITPICKER_${language}_E2E`]: '1' })));
      expect(
        [...enabled.values()].every((seconds) => seconds > 0 && Number.isInteger(seconds)),
      ).toBe(true);
      expect(enabled).not.toEqual(ordinary);
      vi.unstubAllEnvs();
      expect(readDurations(durationFile(process.env))).toEqual(ordinary);
    },
  );
});

describe('assignShards', () => {
  it('gives no files to no shards', () => {
    expect(assignShards(files, durations, 0)).toEqual([]);
  });

  it('puts every file in exactly one shard', () => {
    const counts = [1, 2, 3, 6];
    const assignments = counts.map((count) => assignShards(files, durations, count));
    expect(assignments.map((shards) => shards.length)).toEqual(counts);
    expect(assignments.map((shards) => shards.flat().toSorted())).toEqual(counts.map(() => files));
  });

  it('gives each shard the heaviest file left when it is the lightest', () => {
    expect(assignShards(files, durations, 3)).toEqual([
      ['a.test.mjs'],
      ['b.test.mjs', 'e.test.mjs'],
      ['c.test.mjs', 'd.test.mjs', 'f.test.mjs'],
    ]);
  });

  it('does not depend on the order the runner lists the files in', () => {
    expect(assignShards(files.toReversed(), durations, 4)).toEqual(
      assignShards(files, durations, 4),
    );
  });

  it('weighs a file with no recorded duration as one second', () => {
    expect(
      heaviestFirst(['z.test.mjs', 'y.test.mjs', 'x.test.mjs'], new Map([['z.test.mjs', 2]])),
    ).toEqual(['z.test.mjs', 'x.test.mjs', 'y.test.mjs']);
  });
});

describe('a profile that cannot be used', () => {
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-profile-'));

  afterAll(() => {
    rmSync(folder, { recursive: true, force: true });
  });

  it.each([
    { text: '[]', problem: 'must hold an object of seconds by test file' },
    { text: 'null', problem: 'must hold an object of seconds by test file' },
    { text: '1', problem: 'must hold an object of seconds by test file' },
    { text: '{"a.test.mts":"slow"}', problem: 'must hold a number of seconds for a.test.mts' },
  ])('refuses $text', ({ text, problem }) => {
    const profile = path.join(folder, 'profile.json');
    writeFileSync(profile, text);

    expect(() => readDurations(profile)).toThrow(problem);
  });
});

describe('createDurationSequencer', () => {
  const root = path.resolve('/repository');
  const specification = (file: string): { moduleId: string } => ({
    moduleId: path.join(root, file),
  });
  const specifications = files.map(specification);

  it('runs its own shard, heaviest file first', () => {
    const context = { config: { root, shard: { index: 3, count: 3 } } };
    const sequencer = createDurationSequencer(context, durations);
    const shard = sequencer.shard(specifications);
    expect(shard).toEqual(['c.test.mjs', 'd.test.mjs', 'f.test.mjs'].map(specification));
    expect(sequencer.sort(shard.toReversed())).toEqual(shard);
  });

  it('starts the heaviest files first when the suite is not sharded', () => {
    const sequencer = createDurationSequencer({ config: { root } }, durations);
    expect(sequencer.sort(specifications.toReversed()).slice(0, 2)).toEqual([
      specification('a.test.mjs'),
      specification('b.test.mjs'),
    ]);
  });

  it('refuses to shard a run without a valid shard', () => {
    const unsharded = createDurationSequencer({ config: { root } }, durations);
    const outOfRange = createDurationSequencer(
      { config: { root, shard: { index: 4, count: 3 } } },
      durations,
    );
    expect(() => unsharded.shard(specifications)).toThrow('valid --shard');
    expect(() => outOfRange.shard(specifications)).toThrow('valid --shard');
  });

  it('reads the recorded durations of this repository', () => {
    expect(
      [...readDurations(durationFile(process.env)).values()].every((seconds) =>
        Number.isInteger(seconds),
      ),
    ).toBe(true);
  });
});

describe('mergeDurations', () => {
  const root = path.resolve('/repository');
  const measured = (file: string, milliseconds: number): MeasuredModule => ({
    moduleId: path.join(root, file),
    diagnostic: {
      environmentSetupDuration: 0,
      prepareDuration: 100,
      collectDuration: 200,
      setupDuration: 0,
      duration: milliseconds,
    },
  });

  it('records whole seconds, setup and import included, for files over a second', () => {
    const modules = [measured('slow.test.mjs', 12_000), measured('quick.test.mjs', 400)];
    expect(mergeDurations(new Map(), modules, root)).toEqual({ 'slow.test.mjs': 13 });
  });

  it('replaces the files it measured and keeps the others', () => {
    const previous = new Map([
      ['quick.test.mjs', 5],
      ['core/other.test.mjs', 7],
    ]);
    const modules = [measured('quick.test.mjs', 400), measured('slow.test.mjs', 1500)];
    expect(mergeDurations(previous, modules, root)).toEqual({
      'core/other.test.mjs': 7,
      'slow.test.mjs': 2,
    });
  });
});
