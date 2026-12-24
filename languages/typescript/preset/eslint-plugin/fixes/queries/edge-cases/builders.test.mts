import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import ts from 'typescript';
import { afterAll, describe, expect, it } from 'vitest';
import { typedIoProject } from '../../../test-support/projects/typed-io-project.mts';
import { probed as typedProbe } from '../../support/test-support/probe.mts';
import { probed } from '../../test-support/probe-calls.mts';
import { pluralOf, printedType } from '../batch/text.mts';
import { scalarOf, valueOf } from '../batch/lookups/lookup-plan.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-printed-type-'));
afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const members = Array.from({ length: 30 }, (_, index) => `member${String(index)}: string`);
const declarations = [
  'declare const short: { id: number };',
  'declare const loose: any;',
  `declare const long: { ${members.join('; ')} };`,
];

function printed(): (string | undefined)[] {
  const file = path.join(root, 'types.ts');
  writeFileSync(file, declarations.join('\n'));
  const program = ts.createProgram([file], { noEmit: true, types: [] });
  const checker = program.getTypeChecker();
  return (program.getSourceFile(file)?.statements ?? [])
    .flatMap((statement) =>
      ts.isVariableStatement(statement) ? [...statement.declarationList.declarations] : [],
    )
    .map((node) => printedType(checker, checker.getTypeAtLocation(node), node));
}

describe('the type written into a batch', () => {
  it('leaves out any and types too long to read', () => {
    expect(printed()).toStrictEqual(['{ id: number; }', undefined, undefined]);
  });
});

describe('naming a collection', () => {
  it.each([
    ['user', 'users'],
    ['tags', 'tags'],
    ['entity', 'entities'],
    ['box', 'boxes'],
    ['class', 'classes'],
  ])('writes %s as %s', (name, plural) => {
    expect(pluralOf(name)).toBe(plural);
  });
});

describe('reading a lookup', () => {
  it('finds no scalar type without type information', () => {
    const found = probed({ code: 'id;', selector: 'Identifier' }, (context, node) =>
      scalarOf({ context }, node),
    );
    expect(found).toStrictEqual([undefined]);
  });

  it('finds no scalar type for a flag', () => {
    const { typed } = typedIoProject('scalar-types', '', {}, {});
    const source = typed('declare const flag: boolean;\nflag;');
    const found = typedProbe(
      { ...source, root: source.filename?.replace(/\/src\/[^/]+$/u, '') },
      'ExpressionStatement > Identifier',
      (node, context) => scalarOf({ context }, node),
    );
    expect(found).toStrictEqual([undefined]);
  });

  it('finds no value for a property that is not there', () => {
    const found = probed({ code: '({ a: 1 });', selector: 'ObjectExpression' }, (_context, node) =>
      node.type === AST_NODE_TYPES.ObjectExpression ? valueOf(node, 'where') : undefined,
    );
    expect(found).toStrictEqual([undefined]);
  });
});
