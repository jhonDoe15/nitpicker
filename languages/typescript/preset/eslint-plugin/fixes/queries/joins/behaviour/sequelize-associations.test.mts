import { describe, expect, it } from 'vitest';
import { typeServices } from '../../../../rules/security/security-values.mts';
import { isHasMany } from '../sequelize-associations.mts';
import { probed } from '../../../support/test-support/probe.mts';
import { joinProject } from '../test-support/join-project.mts';

const MODELS = [
  'declare const Order: any;',
  'declare const HasMany: any;',
  'declare const Other: any;',
  "const key = 'computed';",
  'Order.hasMany(Line);',
  'Order.hasMany(Line, key);',
  'Order.hasMany(Line, { as: key });',
  'Order.hasMany(Line, { through: 1 });',
  "Order.hasMany(Line, { as: 'lines' });",
  "Order.other(Line, { as: 'others' });",
  "Order.nested.hasMany(Line, { as: 'nested' });",
  'export class Cart {',
  "  @Other('x') wrong: unknown;",
  '  @HasMany plain: unknown;',
  '  @HasMany() items: unknown;',
  '}',
  'export default class {',
  '  @HasMany() anonymous: unknown;',
  '}',
].join('\n');

const source = joinProject({ 'src/models.ts': MODELS });

function associated(pairs: readonly (readonly [string, string])[]): boolean[][] {
  return probed(source('export {};'), 'Program', (_node, context) => {
    const program = typeServices(context)?.program;
    return pairs.map(
      ([owner, name]) => program !== undefined && isHasMany(program, { owner, name }),
    );
  });
}

describe('isHasMany', () => {
  it('knows the associations declared by a call or a decorator', () => {
    expect(
      associated([
        ['Order', 'lines'],
        ['Cart', 'items'],
      ]),
    ).toStrictEqual([[true, true]]);
  });

  it('ignores what does not name a hasMany association', () => {
    expect(
      associated([
        ['Order', 'computed'],
        ['Order', 'others'],
        ['Order', 'nested'],
        ['Cart', 'wrong'],
        ['Cart', 'plain'],
        ['default', 'anonymous'],
      ]),
    ).toStrictEqual([[false, false, false, false, false, false]]);
  });
});
