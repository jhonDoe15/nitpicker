import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  temporaryProjectMaker,
  temporaryRootMaker,
} from '../../core/test-support/temporary-roots.mts';
import {
  EXPECTED_DIFFERENCES,
  applies,
  compareCommand,
  coversDifference,
  expectedDifferences,
  compareRuns,
  platformRunOf,
  referenceProblems,
} from './compare-runs.mts';
import { coverageEvidenceNotes } from './coverage-evidence.mts';
import { type PlatformRun, findingKey } from './smoke.mts';

const project = temporaryProjectMaker('compare-command-');
const temporaryRoot = temporaryRootMaker('compare-report-');

const GREET = 'src/main/features/greeting/domain/greet.ts';

function platformRun(findings: readonly string[] = [], exitCode: number | undefined = 1) {
  const caught = findingKey({
    tool: 't',
    rule: 'r',
    path: GREET,
    identity: 'i',
    classification: 'enforceable',
  });
  const part = { toolErrors: [], toolErrorMessages: [] };
  return {
    sample: 'typescript',
    runtime: 'node',
    platform: 'linux',
    all: { ...part, exitCode: 0, findings: [...findings] },
    change: { ...part, exitCode, findings: [caught] },
  } satisfies PlatformRun;
}

function directoryWith(run?: unknown): string {
  return project(run === undefined ? {} : { 'typescript.json': JSON.stringify(run) });
}

describe('the compare-runs command', () => {
  it('writes an empty report when the runs agree', () => {
    const report = path.join(temporaryRoot(), 'out/comparison.txt');

    compareCommand([
      directoryWith(platformRun()),
      directoryWith(platformRun()),
      '--report',
      report,
    ]);

    expect(readFileSync(report, 'utf8')).toBe('\n');
  });

  it('fails and writes the problems when a run differs or is missing', () => {
    const report = path.join(temporaryRoot(), 'comparison.txt');
    const other = platformRun(['["t","r","f","i","enforceable"]']);
    const args = [
      directoryWith(platformRun()),
      directoryWith(other),
      directoryWith(),
      '--report',
      report,
    ];

    expect(() => {
      compareCommand(args);
    }).toThrow('The runs differ from the reference run');
    const lines = readFileSync(report, 'utf8').split('\n');
    expect(lines.filter((line) => line.endsWith('no run of typescript'))).toHaveLength(1);
    expect(lines.filter((line) => line.startsWith('coverage evidence: no '))).toHaveLength(2);
  });

  it('asks for the reference directory', () => {
    expect(() => {
      compareCommand([]);
    }).toThrow('Name the reference run directory');
  });

  it('refuses a run file with a key that is not a list or an exit code that is not a number', () => {
    const broken = { ...platformRun(), change: { ...platformRun().change, findings: ['{}'] } };
    const wordy = { ...platformRun(), change: { ...platformRun().change, exitCode: 'one' } };

    expect(() => compareRuns(platformRun(), broken)).toThrow('must be a list');
    expect(() => platformRunOf(wordy)).toThrow('exitCode must be a number');
    const unfinished = {
      ...platformRun(),
      change: { ...platformRun().change, exitCode: undefined },
    };

    expect(platformRunOf(unfinished).change.exitCode).toBeUndefined();
  });

  it('names a reference run whose --all exit code is unexpected', () => {
    const run = platformRun();

    expect(referenceProblems({ ...run, all: { ...run.all, exitCode: 2 } })).toEqual([
      'typescript on linux with node: --all exited 2, not 0',
    ]);
  });

  it('expects a documented difference only on its platform and analyzer', () => {
    const python = { ...platformRun(), sample: 'python' };
    const [documented] = EXPECTED_DIFFERENCES;
    const found = { part: 'all', kind: 'findings', key: '["mutation"]', sign: '+' } as const;
    const plain = { sample: 'python', analyzer: 'mutation', reason: '' };

    expect(expectedDifferences(python)).toEqual([]);
    expect(expectedDifferences({ ...python, platform: 'win32' })).toEqual([documented]);
    expect(coversDifference(plain, found)).toBe(true);
    expect(applies({ ...plain, runtime: 'deno' }, python)).toBe(false);
  });

  it('notes an empty coverage report as holding no file', () => {
    const directory = project({
      'typescript-reports/coverage-evidence/change/base-coverage-final.json': 'null',
    });
    const run = { ...platformRun(), change: { ...platformRun().change, findings: [] } };

    expect(coverageEvidenceNotes(directory, platformRun(), run)).toEqual([
      `coverage evidence: typescript base keys for ${GREET}: [] of 0 files`,
      'coverage evidence: no head coverage report kept for typescript',
    ]);
  });

  it('notes no file for a finding key that names none', () => {
    const directory = temporaryRoot();
    writeFileSync(path.join(directory, 'unused'), '');
    const odd = platformRun();
    const run = { ...odd, change: { ...odd.change, findings: ['{"not":"a list"}', '["t"]'] } };

    expect(coverageEvidenceNotes(directory, platformRun(), run)).toHaveLength(2);
  });
});
