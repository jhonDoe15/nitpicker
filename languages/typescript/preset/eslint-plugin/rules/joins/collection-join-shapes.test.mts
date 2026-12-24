import { rmSync } from 'node:fs';
import { afterAll, describe, expect, it } from 'vitest';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-multiple-collection-joins.mts';
import { caseIn, crossed, type JoinError } from './test-support/join-cases.mts';
import { ormProject } from './test-support/orm-stubs.mts';

const SHAPES = `
import { Model } from 'sequelize';
export class Note { id!: number; }
export interface Reference { links: Note[]; pages: Note[]; }
export class Book {
  id!: number;
  lazyNotes!: Promise<Note[]>;
  extras!: Note[];
  deepNotes!: Promise<Promise<Promise<Promise<Promise<Note[]>>>>>;
  reference!: Reference;
}
export type Shelf = Record<'first' | 'second', Note[]>;
export class Payment extends Model { declare id: number; declare refunds?: Refund[]; declare fees?: Fee[]; }
export class Refund extends Model { declare reason: string; }
export class Fee extends Model { declare amount: number; }
export class Shipment extends Model { declare code: string; }
export class Cart extends Model {
  declare title: string;
  declare payments?: Payment[];
  declare shipments?: Shipment[];
}
`;
const root = ormProject({ 'src/shapes.ts': SHAPES });
afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const TYPEORM = [
  "import { EntityManager, Repository } from 'typeorm';",
  "import { Book, Shelf } from './shapes';",
  'declare const books: Repository<Book>;',
  'declare const frozen: Repository<Readonly<Book>>;',
  'declare const shelves: Repository<Shelf>;',
  'declare const manager: EntityManager;',
  'declare const alias: string;',
  'declare const extra: object;',
  'declare const loose: any;',
  'declare const endless: { find(options: object): { then(done: (rows: unknown) => void): void; relations: string } };',
].join('\n');
const SEQUELIZE = [
  "import { Cart, Fee, Payment, Refund, Shipment } from './shapes';",
  'declare const db: { Payment: typeof Payment; Shipment: typeof Shipment };',
  'declare const registry: { Unknown: unknown };',
  'declare const chosen: string;',
  'declare function findAll(options: object): void;',
].join('\n');
const MIKRO = [
  "import { EntityManager, LoadStrategy } from '@mikro-orm/core';",
  "import { Author } from './entities';",
  'declare const em: EntityManager;',
].join('\n');

const typed = (header: string, body: string) => caseIn(root, { header, body });
const invalid = (header: string, body: string, errors: JoinError[]) =>
  caseIn(root, { header, body, errors });

typescriptRuleTester({ project: './tsconfig.json', tsconfigRootDir: root }).run(
  'no-multiple-collection-joins on less common shapes',
  rule,
  {
    valid: [
      typed(TYPEORM, "return loose.createQueryBuilder('b').leftJoinAndSelect('b.extras', 'e');"),
      typed(TYPEORM, 'declare function find(o: object): void; return find({ relations: [] });'),
      typed(TYPEORM, "return books.find({ relations: ['deepNotes', 'extras'] });"),
      typed(
        TYPEORM,
        "return manager.createQueryBuilder().from(Book, alias).leftJoinAndSelect('b.extras', 'e').leftJoinAndSelect('b.lazyNotes', 'n').getMany();",
      ),
      typed(
        TYPEORM,
        "return manager.createQueryBuilder().select('b').from('books', 'b').leftJoinAndSelect('b.extras', 'e').leftJoinAndSelect('b.lazyNotes', 'n').getMany();",
      ),
      typed(SEQUELIZE, 'return findAll({ include: [Payment, Shipment] });'),
      typed(
        SEQUELIZE,
        'return Cart.findAll({ include: [{ model: registry.Unknown }, { model: Shipment }] });',
      ),
      typed(SEQUELIZE, "return Cart.findAll({ include: [{ model: 'payments' }, Shipment] });"),
      typed(SEQUELIZE, 'return Cart.findAll({ include: [{ where: {} }, Shipment] });'),
      typed(SEQUELIZE, 'return Cart.findAll({ include: [{ association: chosen }, Shipment] });'),
      typed(SEQUELIZE, 'return Cart.findAll({ include: Payment });'),
      typed(MIKRO, "return em.find(Author, {}, { populate: ['*'] });"),
      typed(MIKRO, "return em.find(Author, {}, { populate: ['books', '$infer'] });"),
      typed(MIKRO, "return em.find(Author, {}, { populate: 'books' });"),
      typed(
        MIKRO,
        "return em.find(Author, {}, { populate: ['books', 'prizes'], strategy: LoadStrategy.SELECT_IN });",
      ),
    ],
    invalid: [
      invalid(
        SEQUELIZE,
        "return Cart.findAll({ include: ['payments', 'shipments', 'missing'] });",
        crossed('sequelize', 'payments', 'shipments'),
      ),
      invalid(
        TYPEORM,
        "return books.find({ relations: ['lazyNotes', 'extras'] });",
        crossed('typeorm', 'lazyNotes', 'extras'),
      ),
      invalid(
        TYPEORM,
        "return books.find({ relations: ['reference.links', 'reference.pages'] });",
        crossed('typeorm', 'reference.links', 'reference.pages'),
      ),
      invalid(
        TYPEORM,
        "return frozen.find({ relations: ['lazyNotes', 'extras'] });",
        crossed('typeorm', 'lazyNotes', 'extras'),
      ),
      invalid(
        TYPEORM,
        "return shelves.find({ relations: ['first', 'second'] });",
        crossed('typeorm', 'first', 'second'),
      ),
      invalid(
        TYPEORM,
        "return books.find({ relations: ['lazyNotes', , 'extras'] });",
        crossed('typeorm', 'lazyNotes', 'extras'),
      ),
      invalid(
        TYPEORM,
        'return books.find({ relations: { lazyNotes: true, ...extra, extras: true } });',
        crossed('typeorm', 'lazyNotes', 'extras'),
      ),
      invalid(
        SEQUELIZE,
        'return Cart.findAll({ include: [Payment, Shipment] });',
        crossed('sequelize', 'payments', 'shipments'),
      ),
      invalid(
        SEQUELIZE,
        'return Cart.findAll({ include: [{ model: db.Payment }, db.Shipment] });',
        crossed('sequelize', 'payments', 'shipments'),
      ),
      invalid(
        SEQUELIZE,
        'return Cart.findAll({ include: [, { association: Cart.associations.payments }, Shipment] });',
        crossed('sequelize', 'payments', 'shipments'),
      ),
      invalid(
        SEQUELIZE,
        'return Cart.findAll({ include: { model: Payment, include: [Refund, Fee] } });',
        crossed('sequelize', 'payments.refunds', 'payments.fees'),
      ),
    ],
  },
);

describe('the ORM stub project', () => {
  it('refuses to write outside its own root', () => {
    expect(() => ormProject({ '../outside.ts': '' })).toThrow(/^\.\.\/outside\.ts is outside /u);
  });
});
