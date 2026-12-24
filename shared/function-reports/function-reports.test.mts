import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../test-support/temp-projects.mts';
import { ingestCrapRows } from './lizard-crap.mts';
import { methodText, readStructureFunctions, structureFindings } from './structure-report.mts';

const project = useTempProjects('nitpicker-function-reports-');

describe('readStructureFunctions', () => {
  it.each(['{"functions": "none"}', '{"functions": [1]}', '7'])(
    'reads no functions from the report %s',
    (text) => {
      const root = project({ 'structure.json': text });

      expect(readStructureFunctions(root)).toEqual([]);
    },
  );
});

describe('structureFindings', () => {
  const entry = { name: 'f', file: 'a.go', start: 1, end: 1, lines: 99 };

  it('anchors a finding to the text of its function, when it has any', () => {
    const root = project({ 'a.go': 'func f() {}\n' });
    const withText = structureFindings([entry], root);
    const withoutText = structureFindings([entry], root, { textOf: () => '' });

    expect(withText).toHaveLength(1);
    expect(withoutText).toHaveLength(1);
    expect(withText).not.toEqual(withoutText);
  });

  it('refuses a source path outside the project', () => {
    expect(() => methodText(new Map(), project({}), { ...entry, file: '../a.go' })).toThrow(
      'Source path escapes the project: ../a.go',
    );
  });
});

describe('ingestCrapRows', () => {
  it('leaves out a function of a file outside the project', () => {
    const row = { ccn: 9, file: '/elsewhere/a.go', start: 1, end: 2 };

    expect(ingestCrapRows([row], { root: '/project' }, () => ({ coverage: 0 })).findings).toEqual(
      [],
    );
  });

  it('names a function after its long name, or nothing, when the coverage names none', () => {
    const rows = [
      { ccn: 9, file: 'a.go', longName: 'long', start: 1, end: 2 },
      { ccn: 9, file: 'a.go', start: 3, end: 4 },
    ];
    const { findings } = ingestCrapRows(rows, {}, () => ({ coverage: 0 }));

    expect(findings.map(({ symbol }) => symbol)).toEqual(['long', '']);
  });
});
