import { mkdirSync, symlinkSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../git/test-support/fixture-files.mts';
import { commit, useGitFixtures } from '../../git/test-support/git-repository.mts';
import { runStamp, runWorkingTree, workingTreeDigest as digestResult } from './run-stamp.mts';

const { createGitRepository, temporaryRoot } = useGitFixtures();
const OUTPUT = 'reports/quality/diff';

function workingTreeDigest(root: string, output: string): string | undefined {
  const result = digestResult(root, output);
  return result.kind === 'digest' ? result.value : undefined;
}

function repository() {
  return createGitRepository({
    'src/a.ts': 'export const a = 1;\n',
    '.gitignore': 'node_modules/\n',
  }).root;
}

describe('workingTreeDigest', () => {
  it('stays the same while nothing changes, whatever the run wrote to the output folder', () => {
    const root = repository();
    const before = workingTreeDigest(root, OUTPUT);

    writeFiles(root, { [`${OUTPUT}/summary.json`]: '{}\n' });

    expect(before).toMatch(/^[0-9a-f]{64}$/u);
    expect(workingTreeDigest(root, OUTPUT)).toBe(before);
    expect(workingTreeDigest(root, path.join(root, OUTPUT))).toBe(before);
  });

  it('leaves out only the output folder when its name is a Git pattern', () => {
    const root = createGitRepository({ 'out[1]/a.ts': 'a\n', out1: 'a\n' }).root;
    const digest = () => workingTreeDigest(root, 'out[1]');
    const before = digest();
    writeFiles(root, { 'out[1]/a.ts': 'b\n' });
    const written = digest();
    writeFiles(root, { out1: 'b\n' });

    expect(written).toBe(before);
    expect(digest()).not.toBe(before);
  });

  it.each([
    ['an edited tracked file', { 'src/a.ts': 'export const a = 2;\n' }],
    ['a new untracked file', { 'src/b.ts': 'export const b = 1;\n' }],
  ])('changes with %s', (_name, files) => {
    const root = repository();
    const before = workingTreeDigest(root, OUTPUT);

    writeFiles(root, files);

    expect(workingTreeDigest(root, OUTPUT)).not.toBe(before);
  });

  it('changes when an untracked file is edited and when a commit moves HEAD', () => {
    const root = repository();
    writeFiles(root, { 'src/b.ts': 'export const b = 1;\n' });
    const untracked = workingTreeDigest(root, OUTPUT);
    writeFiles(root, { 'src/b.ts': 'export const b = 2;\n' });
    const edited = workingTreeDigest(root, OUTPUT);
    commit(root, 'add b');

    expect(edited).not.toBe(untracked);
    expect(workingTreeDigest(root, OUTPUT)).not.toBe(edited);
  });

  it('changes when an untracked file whose name starts with two dots is edited', () => {
    const root = repository();
    writeFiles(root, { '..draft': 'one\n' });
    const before = workingTreeDigest(root, OUTPUT);

    writeFiles(root, { '..draft': 'two\n' });

    expect(workingTreeDigest(root, OUTPUT)).not.toBe(before);
  });

  it.runIf(process.platform === 'linux')('covers a file whose name is no UTF-8', () => {
    const root = repository();
    const before = workingTreeDigest(root, OUTPUT);

    writeFileSync(Buffer.concat([Buffer.from(`${root}/`), Buffer.from([0xff])]), 'one\n');

    expect(workingTreeDigest(root, OUTPUT)).toMatch(/^[0-9a-f]{64}$/u);
    expect(workingTreeDigest(root, OUTPUT)).not.toBe(before);
  });

  it('ignores the output folders of both kinds of run, and a custom output folder', () => {
    const root = repository();
    const before = workingTreeDigest(root, OUTPUT);
    const custom = workingTreeDigest(root, 'custom-output');

    writeFiles(root, { 'reports/quality/snapshot/summary.json': '{}\n' });
    expect(workingTreeDigest(root, OUTPUT)).toBe(before);

    writeFiles(root, { 'custom-output/report.txt': 'x\n' });
    expect(workingTreeDigest(root, 'custom-output')).toBe(custom);
  });

  it('still gives a digest with a nested repository, a directory symlink and a vanished file', () => {
    const root = repository();
    const before = workingTreeDigest(root, OUTPUT);
    mkdirSync(path.join(root, 'nested/.git'), { recursive: true });
    writeFileSync(path.join(root, 'nested/.git/HEAD'), 'ref: refs/heads/main\n');
    symlinkSync(path.join(root, 'src'), path.join(root, 'link-to-src'));
    symlinkSync(path.join(root, 'missing'), path.join(root, 'dangling'));

    expect(workingTreeDigest(root, OUTPUT)).toMatch(/^[0-9a-f]{64}$/u);
    expect(workingTreeDigest(root, OUTPUT)).not.toBe(before);
  });

  it('follows the size and time of a large untracked file instead of reading it', () => {
    const root = repository();
    writeFileSync(path.join(root, 'big.bin'), Buffer.alloc(2 * 1024 * 1024));
    const before = workingTreeDigest(root, OUTPUT);

    utimesSync(path.join(root, 'big.bin'), new Date(0), new Date(1000));

    expect(workingTreeDigest(root, OUTPUT)).not.toBe(before);
  });

  it('is unavailable outside a git repository', () => {
    expect(digestResult(temporaryRoot('nitpicker-no-git-'), OUTPUT).kind).toBe('unavailable');
  });
});

describe('runStamp', () => {
  it('gives the time of the run and the digest of the working tree', () => {
    const root = repository();

    expect(runStamp({ projectRoot: root, outputRoot: OUTPUT, now: new Date(0) })).toEqual({
      generatedAt: '1970-01-01T00:00:00.000Z',
      workingTree: workingTreeDigest(root, OUTPUT),
    });
  });

  it('leaves the digest out when there is no repository', () => {
    const stamp = runStamp({ projectRoot: temporaryRoot('nitpicker-no-git-'), outputRoot: OUTPUT });

    expect(Object.keys(stamp)).toEqual(['generatedAt']);
  });
});

describe('one digest for the projects of a run', () => {
  const RUN_OUTPUT = 'reports/quality/snapshot';

  it('is the one each project makes itself, whatever the run wrote for them', () => {
    const root = createGitRepository({ 'a/a.ts': 'a\n', 'b/b.ts': 'b\n' }).root;
    const folders = ['a', 'b'].map((name) => path.join(root, name));
    const output = path.join(root, RUN_OUTPUT);
    const before = workingTreeDigest(path.join(root, 'a'), path.join(output, 'a'));

    writeFiles(root, {
      [`${RUN_OUTPUT}/a/summary.json`]: '{}\n',
      'b/reports/quality/diff/summary.json': '{}\n',
    });

    expect(runWorkingTree(root, output, folders)).toBe(before);
  });

  it('is missing outside a repository', () => {
    expect(runWorkingTree(temporaryRoot('nitpicker-run-stamp-'), OUTPUT, [])).toBeUndefined();
  });

  it('stamps the reports about a shared head, and only those', () => {
    const root = repository();
    const run = { projectRoot: root, outputRoot: OUTPUT };

    expect(runStamp({ ...run, sharedHead: { workingTree: 'shared' } }).workingTree).toBe('shared');
    expect(runStamp({ ...run, sharedHead: {} }).workingTree).toBe(workingTreeDigest(root, OUTPUT));
  });
});
