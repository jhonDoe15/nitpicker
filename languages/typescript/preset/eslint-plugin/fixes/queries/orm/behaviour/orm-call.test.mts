import { describe, expect, it } from 'vitest';
import { typedIoProject } from '../../../../test-support/projects/typed-io-project.mts';
import { ormCall } from '../orm-call.mts';
import { callOf, probed } from '../../../support/test-support/probe.mts';

const PACKAGES = {
  typeorm: [
    'export declare class Repository { find(): void; }',
    'export declare class Generic<T> { find(): T; }',
  ].join('\n'),
  ioredis: 'export declare class Redis { get(key: string): void; }',
};
const HEADER = "import { Generic, Repository } from 'typeorm';\nimport { Redis } from 'ioredis';\n";

const { typed } = typedIoProject('orm-call-shapes', '', {}, PACKAGES);
const older = typedIoProject(
  'orm-call-interfaces',
  '',
  {},
  { typeorm: 'export interface Repository { find(): void; }' },
);

function orms(body: string): (string | undefined)[] {
  return ormsIn(typed(`${HEADER}${body}`));
}

function ormsIn(source: ReturnType<typeof typed>): (string | undefined)[] {
  const root = source.filename?.replace(/\/src\/[^/]+$/u, '');
  return probed({ ...source, root }, 'CallExpression', (node, context) => {
    return ormCall(context, callOf(node))?.orm;
  });
}

describe('ormCall', () => {
  it.each([
    ['declare const r: Repository;\nr.find();', undefined],
    ["declare const r: Pick<Repository, 'find'>;\nr.find();", undefined],
    ["declare const r: Redis;\nr.get('a');", 'ioredis'],
    ["declare const r: Pick<Redis, 'get'>;\nr.get('a');", undefined],
    ['declare const r: Repository | Generic<number>;\nr.find();', undefined],
    ['const local = { find() {} };\nlocal.find();', undefined],
    ['declare const r: any;\nr.find();', undefined],
  ])('names the client behind %j', (body, orm) => {
    expect(orms(body)).toStrictEqual([orm]);
  });

  it('names no typeorm repository without an entity', () => {
    const source = older.typed(
      "import { Repository } from 'typeorm';\ndeclare const r: Repository;\nr.find();",
    );
    expect(ormsIn(source)).toStrictEqual([undefined]);
  });

  it('knows no client without type information', () => {
    expect(
      probed('repo.find();', 'CallExpression', (node, context) => ormCall(context, callOf(node))),
    ).toStrictEqual([undefined]);
  });
});
