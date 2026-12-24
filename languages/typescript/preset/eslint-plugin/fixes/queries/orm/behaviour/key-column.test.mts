import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { keyColumn } from '../key-column.mts';
import type { OrmCall } from '../orm-call.mts';
import { probed } from '../../../support/test-support/probe.mts';

describe('keyColumn', () => {
  it.each([
    ['a redis call', { orm: 'ioredis', model: undefined }],
    ['a prisma call without a model', { orm: 'prisma', model: undefined }],
    ['a prisma client without a schema beside it', { orm: 'prisma', model: 'User' }],
  ] as const)('knows no column for %s', (_name, shape) => {
    expect(
      probed('repo.find();', 'MemberExpression', (node, context) => {
        const call: OrmCall | undefined =
          node.type === AST_NODE_TYPES.MemberExpression
            ? {
                ...shape,
                pkg: '@prisma/client',
                version: undefined,
                method: 'find',
                receiver: node.object,
                entity: undefined,
                declarationFile: '/nowhere/index.d.ts',
              }
            : undefined;
        return call === undefined ? 'no call' : keyColumn(context, call, 'id');
      }),
    ).toStrictEqual([undefined]);
  });
});
