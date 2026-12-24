import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { folded, sourceScripts } from './process-coverage.mts';

const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-fold-'));
const URL_OF_SOURCE = 'file:///project/source.mts';
const lengths = new Map([[URL_OF_SOURCE, 10]]);

function script(url: string, endOffset: number, count = 1) {
  const ranges = [{ startOffset: 0, endOffset, count }];
  return { scriptId: '1', url, functions: [{ functionName: '', isBlockCoverage: true, ranges }] };
}

function dump(name: string, contents: unknown): string {
  const file = path.join(directory, name);
  writeFileSync(file, typeof contents === 'string' ? contents : JSON.stringify(contents));
  return file;
}

afterAll(() => {
  rmSync(directory, { recursive: true, force: true });
});

describe('the scripts kept from a process coverage', () => {
  it('keeps only tracked sources that ran as the file is written', () => {
    const taken = {
      result: [
        script(URL_OF_SOURCE, 10),
        script(URL_OF_SOURCE, 99),
        script('file:///project/other.mts', 10),
        { url: URL_OF_SOURCE },
        { functions: [] },
      ],
    };

    expect(sourceScripts(taken, lengths)).toEqual([script(URL_OF_SOURCE, 10)]);
  });
});

describe('folding the dumps of the processes', () => {
  it('adds the counts of settled dumps and removes them', () => {
    const first = dump('first.json', { result: [script(URL_OF_SOURCE, 10, 2)] });
    const second = dump('second.json', { result: [script(URL_OF_SOURCE, 10, 3)] });
    const warnings: string[] = [];

    const total = folded(
      { result: [] },
      {
        directory,
        sourceLengths: lengths,
        settledBefore: Number.POSITIVE_INFINITY,
        warn: (message) => warnings.push(message),
      },
    );

    expect(total.result.map(({ functions }) => functions[0]?.ranges)).toEqual([
      [{ startOffset: 0, endOffset: 10, count: 5 }],
    ]);
    expect([existsSync(first), existsSync(second), warnings]).toEqual([false, false, []]);
  });

  it('leaves a dump that may still be written', () => {
    const fresh = dump('fresh.json', '{');

    folded(
      { result: [] },
      { directory, sourceLengths: lengths, settledBefore: 0, warn: () => undefined },
    );

    expect(existsSync(fresh)).toBe(true);
    rmSync(fresh);
  });

  it('warns about a settled dump it cannot read', () => {
    const broken = dump('broken.json', '{');
    const warnings: string[] = [];

    folded(
      { result: [] },
      {
        directory,
        sourceLengths: lengths,
        settledBefore: Number.POSITIVE_INFINITY,
        warn: (message) => warnings.push(message),
      },
    );

    expect(warnings.map((message) => message.split(':')[0])).toEqual([
      'skipped the coverage in broken.json',
    ]);
    expect(existsSync(broken)).toBe(false);
  });

  it('takes nothing from a directory that is not there', () => {
    const known = { result: [] };

    const total = folded(known, {
      directory: path.join(directory, 'missing'),
      sourceLengths: lengths,
      settledBefore: 0,
      warn: () => undefined,
    });

    expect(total).toBe(known);
  });
});
