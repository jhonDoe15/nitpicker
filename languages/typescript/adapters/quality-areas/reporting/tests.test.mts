import { describe, expect, it } from 'vitest';
import type { Mutant } from '../typed/mutation.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { hash } from '../../../../../shared/rules/finding-parts.mts';
import { normalizeCoverage, normalizeMutation, withUnreachedMutantsUncovered } from './tests.mts';

describe('coverage with parts left out', () => {
  it('keys a branch without a source hash by its map entry, or by its id', () => {
    const findings = normalizeCoverage(
      {
        '/p/a.ts': { b: { '0': [1, 0], '1': [0] }, branchMap: { '0': { type: 'if' } } },
        '/p/b.ts': {},
      },
      'coverage',
      { projectRoot: '/p', testCount: 0 },
    );

    expect(findings.map(({ rule, path, identity }) => `${rule} ${path} ${identity}`)).toEqual([
      'coverage a.ts branches',
      `changed-branch-coverage a.ts branch-source:${hash(JSON.stringify({ type: 'if' }))}:occurrence:1`,
      `changed-branch-coverage a.ts branch-source:${hash(JSON.stringify({ branchId: '1' }))}:occurrence:1`,
      'coverage b.ts branches',
    ]);
  });
});

function bare(status: string, fields: Partial<Mutant> = {}): Mutant {
  const mutant: Mutant = { ...fields, mutatorName: '', status };
  Reflect.deleteProperty(mutant, 'mutatorName');
  if (status === '') {
    Reflect.deleteProperty(mutant, 'status');
  }
  return mutant;
}

describe('mutants with parts left out', () => {
  it('counts a mutant without a status as unknown and labels one without a mutator', () => {
    const findings = normalizeMutation(
      { files: { 'a.ts': { mutants: [bare('')] }, 'b.ts': {} } },
      'mutation',
    );

    expect(findings.map(({ identity }) => identity)).toEqual([
      `unknown|${hash('')}|${hash('a.ts')}|occurrence:1`,
      'status:Unknown',
    ]);
  });

  it('anchors an ignored mutant that carries a source hash and a column', () => {
    const mutant = bare('Ignored', {
      sourceHash: 'abc',
      location: { start: { line: 2, column: 5 } },
    });

    const [finding] = normalizeMutation({ files: { 'a.ts': { mutants: [mutant] } } }, 'mutation');

    expect([finding?.classification, fieldOf(finding, 'anchor'), finding?.location]).toEqual([
      'enforceable',
      { key: `mutant:unknown|${hash('')}|abc`, requireUnchangedLine: true },
      { line: 2, column: 5 },
    ]);
  });

  it('reads an empty report', () => {
    expect([
      normalizeMutation({}, 'mutation'),
      withUnreachedMutantsUncovered({}, 'perTest'),
    ]).toEqual([[], { files: {} }]);
  });

  it('marks survivors uncovered, also beside a file without mutants', () => {
    const report = { files: { 'a.ts': { mutants: [bare('Survived')] }, 'b.ts': {} } };

    expect(withUnreachedMutantsUncovered(report, 'perTest')).toEqual({
      files: {
        'a.ts': { mutants: [{ status: 'NoCoverage', coveredBy: [] }] },
        'b.ts': { mutants: [] },
      },
    });
  });
});
