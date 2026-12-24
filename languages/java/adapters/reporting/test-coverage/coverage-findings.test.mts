import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { coverageFindings } from './coverage-findings.mts';

const STRUCTURE = 'structure.json';

let root = '';

beforeEach(() => {
  root = mkdtempSync(path.join(tmpdir(), 'nitpicker-coverage-findings-'));
});

afterEach(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('coverageFindings', () => {
  it('names the structure report that was cut off', () => {
    const file = path.join(root, STRUCTURE);
    writeFileSync(file, '[{"file":');
    const context = {
      projectRoot: root,
      reportRoot: root,
      reactorRoot: root,
      kotlin: false,
      quick: true,
      manifest: {},
      module: {},
      sourceRoots: [],
      jacoco: '<report name="app"></report>',
    };

    expect(() => coverageFindings(context, { crapLimit: 9, structureSkipped: false })).toThrow(
      `Cannot read ${file} as JSON`,
    );
  });
});

function fieldsOf(findings: readonly unknown[]): unknown[][] {
  return findings.map((finding) =>
    ['rule', 'path', 'identity'].map((key) => fieldOf(finding, key)),
  );
}

describe('coverageFindings of reports that reach outside the run', () => {
  const report = '<report name="app"></report>';
  const context = (manifest: object, extra: object = {}) => ({
    projectRoot: root,
    reportRoot: root,
    reactorRoot: root,
    kotlin: false,
    quick: false,
    manifest,
    module: {},
    sourceRoots: ['src/main/java'],
    jacoco: report,
    ...extra,
  });
  const options = { crapLimit: 9, structureSkipped: false };

  it('reads no text for a function of a file the project does not have', () => {
    writeFileSync(
      path.join(root, STRUCTURE),
      JSON.stringify([
        {
          file: 'gone/A.java',
          name: 'A.f',
          signature: 'f()',
          startLine: 1,
          endLine: 2,
          complexity: 12,
        },
      ]),
    );

    const findings = coverageFindings(context({}, { quick: true }), options);

    expect(fieldsOf(findings)).toEqual([['crap-coverage-unknown', 'gone/A.java', 'function:f()']]);
  });

  it('reads no mutation report when the tests failed or mutation is off', () => {
    writeFileSync(path.join(root, STRUCTURE), '[]');
    mkdirSync(path.join(root, 'pit'));
    writeFileSync(path.join(root, 'pit/mutations.xml'), '<broken');

    expect([
      coverageFindings(context({ testsFailed: true }), options),
      coverageFindings(context({}, { mutationOff: true }), options),
    ]).toEqual([[], []]);
  });
});
