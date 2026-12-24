import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../test-support/temp-projects.mts';
import { unindexedPrismaRelations } from './prisma-schema.mts';

const project = useTempProjects('nitpicker-prisma-');

describe('Prisma relations', () => {
  it('checks a schema with no datasource and passes over a listed one that is missing', () => {
    const model = [
      'model Post {',
      '  author   User @relation(fields: [authorId], references: [id])',
      '  authorId Int',
      '}',
    ].join('\n');
    const root = project({ 'schema.prisma': model });

    expect(unindexedPrismaRelations(root, ['schema.prisma', 'gone.prisma'])).toEqual([
      { file: 'schema.prisma', model: 'Post', field: 'author', columns: ['authorId'], line: 2 },
    ]);
  });

  it('reports a relation whose field name it cannot read without one', () => {
    const relation = '  @relation(fields: [authorId], references: [id])';
    const root = project({ 'schema.prisma': ['model Post {', relation, '}'].join('\n') });

    expect(unindexedPrismaRelations(root, ['schema.prisma'])).toEqual([
      { file: 'schema.prisma', model: 'Post', field: '', columns: ['authorId'], line: 2 },
    ]);
  });
});
