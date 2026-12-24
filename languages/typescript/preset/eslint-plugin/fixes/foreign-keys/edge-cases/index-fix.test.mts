import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { probed } from '../../test-support/probe-calls.mts';
import { indexFix } from '../index-fix.mts';

const selector = 'Decorator > CallExpression';

function planFor(code: string, orm: string): unknown[] {
  return probed({ code, selector }, (context, node) =>
    node.type === AST_NODE_TYPES.CallExpression
      ? indexFix(context.sourceCode, '/nowhere/order.ts', { node, orm })
      : undefined,
  );
}

const member = (decorator: string, head = '') => `${head}class A { ${decorator} b; }`;
const typeorm = "import { ManyToOne } from 'typeorm';\n";
const mikro = "import { ManyToOne } from '@mikro-orm/core';\n";

describe('index fixes that are not offered', () => {
  it.each([
    ['another ORM', member('@ManyToOne()'), 'drizzle'],
    ['a local decorator', member('@ManyToOne()'), 'TypeORM'],
    ['a local namespace', member('@orm.ManyToOne()'), 'TypeORM'],
    ['a taken Index name', member('@ManyToOne()', `${typeorm}const Index = 1;\n`), 'TypeORM'],
    ['extra arguments', member('@ManyToOne(A, {}, 3)', mikro), 'MikroORM'],
    ['a blocked option', member('@ManyToOne({ unique: true })', mikro), 'MikroORM'],
    ['an unknown argument', member('@ManyToOne(type)', mikro), 'MikroORM'],
  ])('leaves %s alone', (_name, code, orm) => {
    expect(planFor(code, orm)).toStrictEqual([undefined]);
  });
});
