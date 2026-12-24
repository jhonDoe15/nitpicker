import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { prismaKey, prismaSchema } from '../prisma-schema.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-prisma-schema-'));
writeFileSync(
  path.join(root, 'schema.prisma'),
  [
    'datasource db {',
    '  provider = "postgresql"',
    '}',
    'enum Role {',
    '  ADMIN',
    '}',
    'model User {',
    '  id String @id',
    '  age Int? @unique',
    '  tags String[]',
    '  joined DateTime',
    '  code Int @db.Money',
    '}',
  ].join('\n'),
);

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const schema = prismaSchema(path.join(root, 'index.d.ts'));

function keyOf(model: string, property: string) {
  return schema === undefined ? undefined : prismaKey(schema, model, property);
}

mkdirSync(path.join(root, 'folder', 'schema.prisma'), { recursive: true });

describe('prismaSchema', () => {
  it('reads the provider and the enums', () => {
    expect([schema?.provider, [...(schema?.enums ?? [])]]).toStrictEqual(['postgresql', ['Role']]);
  });

  it('knows no schema when the file cannot be read', () => {
    expect(prismaSchema(path.join(root, 'folder', 'index.d.ts'))).toBeUndefined();
  });

  it('knows no schema beside a declaration that has none', () => {
    expect(prismaSchema(path.join(root, 'missing', 'index.d.ts'))).toBeUndefined();
  });
});

describe('prismaKey', () => {
  it('describes a key column', () => {
    expect(keyOf('User', 'id')).toStrictEqual({
      primary: true,
      unique: false,
      type: 'string',
      comparable: true,
    });
  });

  it('does not compare a number stored in an unusual database type', () => {
    expect(keyOf('User', 'code')?.comparable).toStrictEqual(false);
  });

  it.each([
    ['User', 'age'],
    ['User', 'tags'],
    ['User', 'joined'],
    ['User', 'nothing'],
    ['Missing', 'id'],
  ])('has no key for %s.%s', (model, property) => {
    expect(keyOf(model, property)).toBeUndefined();
  });
});
