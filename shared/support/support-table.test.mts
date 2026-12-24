import { readFileSync } from 'node:fs';
import path from 'node:path';
import { parse } from 'yaml';
import { describe, expect, it } from 'vitest';
import { SUPPORT, type Support } from './support-table.mts';
import { fieldOf, textOf } from '../values/readers.mts';
import { floorOf, meetsFloor, versionDifference } from './versions.mts';

const ROOT = path.resolve(import.meta.dirname, '../..');

function text(file: string): string {
  return readFileSync(path.join(ROOT, file), 'utf8');
}

const rows: readonly (readonly [string, Support])[] = Object.entries(SUPPORT);
const manifest: unknown = JSON.parse(text('package.json'));

const rowsInCi = rows.flatMap(([id, row]) =>
  row.ci === undefined ? [] : [[id, row.floor, row.ci] as const],
);

function lowestOfPeer(name: string): string {
  const range = textOf(fieldOf(fieldOf(manifest, 'peerDependencies'), name));
  return (/\d+(?:\.\d+)*/u.exec(range)?.[0] ?? '').replace(/(?<=^\d+\.\d+)(?:\.0)+$/u, '');
}

describe('the table of supported versions', () => {
  it('orders versions by their numbers, not their text', () => {
    expect(versionDifference('22.9', '22.14')).toBeLessThan(0);
    expect(meetsFloor('gradle', '7.5')).toBe(true);
    expect(meetsFloor('gradle', '10.0')).toBe(true);
    expect(meetsFloor('maven', '3.6.2')).toBe(false);
  });

  it('matches the floors package.json declares', () => {
    expect(fieldOf(fieldOf(manifest, 'engines'), 'node')).toBe(`>=${floorOf('node')}`);
  });

  it.each(['typescript', 'vitest', 'jest', 'mocha'] as const)(
    'matches the floor of the %s peer dependency',
    (name) => {
      expect(lowestOfPeer(name)).toBe(floorOf(name));
    },
  );

  it.each([
    ['gradle', 'languages/java/gradle/tasks/tool-host.gradle', "version('7.5')"],
    ['jdkForErrorProne', 'languages/java/gradle/errorprone/error-prone.gradle', 'wanted < 21)'],
    ['jdkForErrorProne', 'languages/java/gradle/tasks/tool-jdk.gradle', 'minimumToolJdk = 21'],
    ['go', 'languages/go/lint/go.mod', 'go 1.27'],
    ['python', 'languages/python/adapters/dependencies/distribution-scan.py', 'MINIMUM = (3, 10)'],
    ['python', 'languages/python/fix/source/script/fix_edits.py', 'MINIMUM_PYTHON = (3, 10)'],
    ['python', 'languages/python/rules/nitpicker_rules.py', 'MINIMUM_PYTHON = (3, 10)'],
  ] as const)('matches the %s floor written in %s', (id, file, written) => {
    expect(written.replace(', ', '.')).toContain(floorOf(id));
    expect(text(file)).toContain(written);
  });

  it('says why a floor has no CI run', () => {
    expect(rows.filter(([, row]) => row.ci === undefined && !row.untested)).toEqual([]);
  });

  it.each(rowsInCi)('runs the %s floor in CI', (_id, floor, ci) => {
    const workflow: unknown = parse(text(`.github/workflows/${ci.workflow}.yml`));
    expect(versionDifference(ci.version, floor)).toBeGreaterThanOrEqual(0);
    expect(`${ci.version}.`.startsWith(`${floor}.`)).toBe(true);
    expect(JSON.stringify(fieldOf(fieldOf(workflow, 'jobs'), ci.job))).toContain(ci.version);
  });
});

describe('versionDifference', () => {
  it('counts a part the version does not print as zero', () => {
    expect(versionDifference('v20', '20.1')).toBe(-1);
  });
});
