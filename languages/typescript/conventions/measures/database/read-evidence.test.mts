import { describe, expect, it } from 'vitest';
import { automaticTables } from './automatic-filters.mts';
import { readEvidence } from './read-evidence.mts';
import { SOFT_DELETE_FILTERS_CONVENTION } from './soft-delete-filters.mts';

describe('the tables that filter their own reads', () => {
  it('are all of them under a Prisma extension', () => {
    expect(automaticTables('db.$extends({ query: { deletedAt: null } })')).toEqual(['auto:all#1']);
  });
});

describe('the reads of soft-deletable tables in a file', () => {
  const read = 'export const rows = await prisma.user.findMany({ where: { deletedAt: null } });\n';

  it.each([
    ['without a read', 'export const a = 1;\n'],
    ['that only mentions one', 'export const select = 1;\n'],
    ['that cannot be parsed', 'const rows = await prisma.user.findMany( ;\n'],
  ])('are none for text %s', (_name, text) => {
    expect(readEvidence(text, 'a.ts')).toEqual([]);
  });

  it('are numbered by table with their guards', () => {
    const text = `${read}export const label = await render(rows);\n`;

    expect(readEvidence(text, 'a.ts')).toEqual(['read:user#1', 'guard:user:col:deletedAt#1']);
  });

  it('are counted up to a limit for each table', () => {
    const rows = Array.from({ length: 41 }, (_, index) =>
      read.replace('rows', `rows${String(index)}`),
    );

    const reads = readEvidence(rows.join(''), 'a.ts').filter((entry) => entry.startsWith('read:'));

    expect(reads).toHaveLength(40);
  });
});

describe('the filters that most reads follow', () => {
  it('names the spelling used most, and ignores keys it cannot use', () => {
    const counts = {
      'nothing#1': 1,
      'read:user#1': 6,
      'guard:user:col:deleted_at#1': 2,
      'guard:user:col:deletedAt#1': 4,
      'guard:user:col:deleted_at#2': 0,
      'guard:user:col:DeletedAt#1': 0,
      'guard:ghost:col:deletedAt#1': 1,
      'guard:user#1': 1,
    };

    expect(SOFT_DELETE_FILTERS_CONVENTION.choose(counts)).toEqual(['user__deletedAt']);
  });
});
