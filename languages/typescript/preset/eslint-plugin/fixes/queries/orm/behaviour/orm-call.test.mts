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
const HEADER = "import { Repository } from 'typeorm';\nimport { Redis } from 'ioredis';\n";

const { typed } = typedIoProject('orm-call-shapes', '', {}, PACKAGES);

function orms(body: string): (string | undefined)[] {
  const source = typed(`${HEADER}${body}`);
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
    ['const local = { find() {} };\nlocal.find();', undefined],
    ['declare const r: any;\nr.find();', undefined],
  ])('names the client behind %j', (body, orm) => {
    expect(orms(body)).toStrictEqual([orm]);
  });

  it('knows no client without type information', () => {
    expect(
      probed('repo.find();', 'CallExpression', (node, context) => ormCall(context, callOf(node))),
    ).toStrictEqual([undefined]);
  });
});
