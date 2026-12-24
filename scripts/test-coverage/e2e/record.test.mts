import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { jsonFile } from '../../../shared/values/json/json-file.mts';
import { fieldOf } from '../../../shared/values/readers.mts';
import { RECORDED_FILE, recordChildCoverage, trackedSources } from './record.mts';

const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-record-')));
const source = path.join(root, 'sign.mjs');
writeFileSync(
  source,
  "export const sign = (value) => (value < 0 ? 'minus' : 'plus');\nsign(Number(process.argv[2]));\n",
);

function record(output: string, command: readonly string[], timing = {}) {
  const warnings: string[] = [];
  return recordChildCoverage({
    root,
    output,
    command,
    sources: [source],
    environment: process.env,
    warn: (message) => warnings.push(message),
    ...timing,
  });
}

function branchCounts(output: string): unknown {
  const recorded = jsonFile(path.join(root, output, RECORDED_FILE));
  return Object.values(fieldOf(fieldOf(recorded, source), 'b') ?? {}).at(-1);
}

afterAll(() => rmSync(root, { recursive: true, force: true }));

describe('recording what a command runs in its processes', () => {
  it('counts the branches the processes took', async () => {
    const code = await record('one', [process.execPath, source, '-1']);

    expect(code).toBe(0);
    expect(branchCounts('one')).toEqual([1, 0]);
  });

  it('adds the coverage the test process recorded itself', async () => {
    await record('first', [process.execPath, source, '-1']);
    const recorded = jsonFile(path.join(root, 'first', RECORDED_FILE));
    mkdirSync(path.join(root, 'both', 'coverage'), { recursive: true });
    writeFileSync(
      path.join(root, 'both', 'coverage', 'coverage-final.json'),
      JSON.stringify(recorded),
    );

    await record('both', [process.execPath, source, '1']);

    expect(branchCounts('both')).toEqual([1, 1]);
  });

  it('folds while the command runs and passes its exit code on', async () => {
    const script = 'setTimeout(() => process.exit(3), 200)';

    const code = await record('slow', [process.execPath, '-e', script], {
      foldIntervalMs: 20,
      settleMs: 1,
    });

    expect(code).toBe(3);
  });

  it('fails when the command is ended by a signal', async () => {
    const script = 'process.kill(process.pid, "SIGKILL")';

    await expect(record('killed', [process.execPath, '-e', script])).resolves.toBe(1);
  });
});

describe('the sources that are recorded', () => {
  it('lists the tracked sources without tests and fixtures', () => {
    const repository = path.resolve(import.meta.dirname, '../../..');
    const sources = trackedSources(repository).map((file) => path.relative(repository, file));

    expect(sources).toContain(path.join('scripts', 'test-coverage', 'coverage-provider.mts'));
    expect(sources.filter((file) => /\.test\.|\/fixtures\/|\.md$/u.test(file))).toEqual([]);
  });
});
