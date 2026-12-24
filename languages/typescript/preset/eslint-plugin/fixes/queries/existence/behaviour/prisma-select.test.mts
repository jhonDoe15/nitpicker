import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { typedIoProject } from '../../../../test-support/projects/typed-io-project.mts';
import { prismaSelectFix } from '../prisma-select.mts';
import { probed } from '../../../support/test-support/probe.mts';

const CLIENT = [
  'type Args = { where?: object; select?: object };',
  'export declare class Delegate<Row> {',
  '  findFirst(args?: Args): Promise<Row | null>;',
  '  findUnique(args?: Args): Promise<Row | null>;',
  '  findFirst2(args?: Args): Promise<Row | null>;',
  '}',
].join('\n');
const HEADER = "import { Delegate } from '@prisma/client';\n";

const { typed } = typedIoProject('prisma-select', '', {}, { '@prisma/client': CLIENT });

function selected(row: string, query: string): (string | undefined)[] {
  const source = typed(
    `${HEADER}declare const rows: Delegate<${row}>;\nexport async function run() { await rows.${query}; }`,
  );
  const root = source.filename?.replace(/\/src\/[^/]+$/u, '');
  return probed({ ...source, root }, 'AwaitExpression', (node, context) =>
    node.type === AST_NODE_TYPES.AwaitExpression &&
    node.argument.type === AST_NODE_TYPES.CallExpression
      ? prismaSelectFix(context, node.argument, node)?.field
      : undefined,
  );
}

describe('prismaSelectFix', () => {
  it.each([
    ['{ name: string; id: number }', 'findFirst()', 'id'],
    ['{ meta: object; at: Date | string; }', 'findFirst({})', 'at'],
    ["{ state: 'on' | 'off' }", 'findUnique({ where: {} })', 'state'],
  ])('selects one scalar of %s in %s', (row, query, field) => {
    expect(selected(row, query)).toStrictEqual([field]);
  });

  it.each([
    ['any', 'findFirst()'],
    ['{ id: number } | { key: number }', 'findFirst()'],
    ['{ meta: object; note: string | undefined }', 'findFirst()'],
    ['{ id: number }', 'findUnique()'],
    ['{ id: number }', 'findFirst(/* all */)'],
    ['{ id: number }', 'findFirst({}, 1)'],
    ['{ id: number }', 'findFirst({ select: {} })'],
    ['{ id: number }', 'findFirst2()'],
  ])('offers nothing for %s in %s', (row, query) => {
    expect(selected(row, query)).toStrictEqual([undefined]);
  });
});
