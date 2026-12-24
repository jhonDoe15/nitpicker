import { describe, expect, it } from 'vitest';
import { relationTypes } from '../../../../rules/joins/relations/relation-types.mts';
import { sequelizeSeparateFix } from '../sequelize-separate.mts';
import { callOf, fixedBy } from '../../../support/test-support/probe.mts';
import { joinProject } from '../test-support/join-project.mts';

const SHOP = [
  "import { Model, type NonAttribute } from 'sequelize';",
  'export class Item extends Model { declare item: string; }',
  'export class Staff extends Model { declare staff: string; }',
  'export class Shop extends Model {',
  '  declare items?: NonAttribute<Item[]>;',
  '  declare staff?: NonAttribute<Staff[]>;',
  '}',
  "Shop.hasMany(Item, { as: 'items' });",
  "Shop.hasMany(Staff, { as: 'staff' });",
].join('\n');
const HEADER = [
  "import { Item, Shop, Staff } from './shop';",
  "import * as models from './shop';",
  '',
].join('\n');

const source = joinProject({ 'src/shop.ts': SHOP });

function separated(query: string): string | undefined {
  const code = `${HEADER}${query}`;
  const selector = 'Program > ExpressionStatement > CallExpression';
  const output = fixedBy(source(code), selector, (node, context) => {
    const call = callOf(node);
    const types = relationTypes(context);
    const options = call.arguments.at(0);
    return types === undefined || options === undefined
      ? undefined
      : sequelizeSeparateFix(context, types, {
          call,
          join: {
            orm: 'sequelize',
            node: options,
            joined: new Map([
              ['items', true],
              ['staff', true],
            ]),
          },
        });
  });
  return output?.slice(HEADER.length);
}

describe('sequelizeSeparateFix', () => {
  it.each([
    [
      'Shop.findAll({ include: [Item, Staff] });',
      'Shop.findAll({ include: [Item, { model: Staff, separate: true }] });',
    ],
    [
      'Shop.findAll({ include: [Item, models.Staff] });',
      'Shop.findAll({ include: [Item, { model: models.Staff, separate: true }] });',
    ],
    [
      "Shop.findAll({ include: ['items', 'staff', 'staff'] });",
      "Shop.findAll({ include: ['items', { association: 'staff', separate: true }, 'staff'] });",
    ],
  ])('separates the second collection of %s', (query, output) => {
    expect(separated(query)).toStrictEqual(output);
  });

  it.each([
    "const second = 'staff';\nShop.findAll({ include: ['items', second] });",
    "Shop.findAll('staff');",
    "Shop.findAll({ include: ['items', 'staff'], order: [, ['id']] });",
    "Shop.findAll({ include: ['items', 'staff'], order: [['id', , 'DESC']] });",
    "const find = Shop.findAll;\nfind({ include: ['items', 'staff'] });",
  ])('declines %s', (query) => {
    expect(separated(query)).toBeUndefined();
  });
});
