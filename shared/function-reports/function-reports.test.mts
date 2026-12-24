import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../test-support/temp-projects.mts';
import { ingestCrapRows } from './lizard-crap.mts';
import { readStructureFunctions } from './structure-report.mts';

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

describe('ingestCrapRows', () => {
  it('names a function after its long name, or nothing, when the coverage names none', () => {
    const rows = [
      { ccn: 9, file: 'a.go', longName: 'long', start: 1, end: 2 },
      { ccn: 9, file: 'a.go', start: 3, end: 4 },
    ];
    const { findings } = ingestCrapRows(rows, {}, () => ({ coverage: 0 }));

    expect(findings.map(({ symbol }) => symbol)).toEqual(['long', '']);
  });
});
