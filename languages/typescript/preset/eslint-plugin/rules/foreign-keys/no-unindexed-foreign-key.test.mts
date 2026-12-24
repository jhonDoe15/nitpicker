import { rmSync } from 'node:fs';
import path from 'node:path';
import { afterAll, expect, it } from 'vitest';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-unindexed-foreign-key.mts';
import { schemaProject } from './test-support/schema-projects.mts';

function manifest(dependencies: string[]) {
  return JSON.stringify({
    dependencies: Object.fromEntries(dependencies.map((name) => [name, '1.0.0'])),
  });
}

const POSTGRES = ['typeorm', 'pg', '@mikro-orm/core', '@mikro-orm/postgresql', 'drizzle-orm'];
const postgres = schemaProject({ 'package.json': manifest(POSTGRES) });
const migrated = schemaProject({
  'package.json': manifest(POSTGRES),
  'src/migrations/1700000000000-Init.ts': 'export class Init1700000000000 {}\n',
});
const mysql = schemaProject({ 'package.json': manifest(['typeorm', 'mysql2']) });
const sqlite = schemaProject({
  'package.json': manifest(['@mikro-orm/core', '@mikro-orm/sqlite']),
});
const mssql = schemaProject({ 'package.json': manifest(['@mikro-orm/core', '@mikro-orm/mssql']) });
const monorepo = schemaProject({
  'package.json': manifest(['mysql2']),
  'packages/db/package.json': manifest(['typeorm']),
  'packages/billing/migrations/1_init.sql': 'create table invoices (id int);\n',
});
const deeplyMigrated = schemaProject({
  'package.json': manifest(POSTGRES),
  'a/b/c/d/e/migrations/1_init.sql': 'create table invoices (id int);\n',
});
const broken = schemaProject({ 'package.json': '{ "dependencies":' });
afterAll(() => {
  for (const root of [postgres, migrated, mysql, sqlite, mssql, monorepo, deeplyMigrated, broken]) {
    rmSync(root, { recursive: true, force: true });
  }
});

const TYPEORM =
  "import { Column, Entity, Index, JoinColumn, ManyToOne, OneToOne, PrimaryColumn, Unique, ViewEntity } from 'typeorm';\n";
const MIKRO =
  "import { Entity, Index, ManyToOne, PrimaryKey, Property, Unique } from '@mikro-orm/core';\n";
const DRIZZLE = [
  "import { index, integer, pgTable, primaryKey, foreignKey, uniqueIndex, unique, pgSchema, pgTableCreator } from 'drizzle-orm/pg-core';",
  "import * as pg from 'drizzle-orm/pg-core';",
  "import { mysqlTable } from 'drizzle-orm/mysql-core';",
  '',
].join('\n');

type ExpectedError = {
  messageId: string;
  data: Record<string, string>;
  suggestions?: { messageId: string; output: string }[];
};
type Case = { code: string; filename: string };

function at(root: string, code: string): Case;
function at(
  root: string,
  code: string,
  errors: ExpectedError[],
): Case & { errors: ExpectedError[] };
function at(
  root: string,
  code: string,
  errors?: ExpectedError[],
): Case | (Case & { errors: ExpectedError[] }) {
  return {
    code,
    filename: path.join(root, 'src/order.ts'),
    ...(errors === undefined ? {} : { errors }),
  };
}

function suggested(
  messageId: string,
  property: string,
  { code, output }: { code: string; output: string },
  root = postgres,
) {
  return at(root, code, [
    {
      messageId,
      data: { property, columns: '' },
      suggestions: [{ messageId: 'addIndex', output }],
    },
  ]);
}

function typeormSuggestion(code: string) {
  return { code, output: code.replace('@ManyToOne(', '@Index() @ManyToOne(') };
}

function mikroSuggestion(code: string, target: string, replacement: string) {
  return { code, output: code.replace(target, replacement) };
}

function drizzle(property: string, code: string) {
  const columns = property
    .split(', ')
    .map((column: string) => `table.${column}`)
    .join(', ');
  return at(postgres, code, [{ messageId: 'Drizzle', data: { property, columns } }]);
}

const ORDER = `${TYPEORM}@Entity() class Order { @ManyToOne(() => Customer) customer: Customer; }`;
const BOOK = `${MIKRO}@Entity() class Book { @ManyToOne(() => Author) author!: Author; }`;
const LINES = `${DRIZZLE}export const lines = pgTable('lines', { id: integer('id').primaryKey(), orderId: integer('order_id').references(() => orders.id) });`;

const COLUMN = "orderId: integer('order_id').references(() => orders.id)";
const extra = (config: string) =>
  `${DRIZZLE}export const lines = pgTable('lines', { ${COLUMN} }, ${config});`;
const order = (decorators: string, member: string) =>
  `${TYPEORM}@Entity() ${decorators} class Order { ${member} }`;
const RELATION = '@ManyToOne(() => Customer) customer: Customer;';

const tester = typescriptRuleTester();

tester.run('no-unindexed-foreign-key', rule, {
  valid: [
    at(postgres, extra('(t) => [primaryKey(t.orderId)]')),
    at(postgres, extra('(t) => [, index().on(t.orderId)]')),
    at(postgres, order('', `static { init(); } @Index() ${RELATION}`)),
    at(postgres, order('', '@ManyToOne(() => Customer) [dynamic]: Customer;')),
    at(
      postgres,
      `${MIKRO}@Entity() class Book { @ManyToOne(() => Author, { joinColumn: 'writer_id' }) author!: Author; @Property({ fieldName: 'writer_id', index: true }) writer!: number; }`,
    ),
    at(
      postgres,
      `${TYPEORM}@Entity() class Order { @Index() @ManyToOne(() => Customer) customer: Customer; }`,
    ),
    at(
      postgres,
      `${TYPEORM}@Entity() @Index(['customer', 'createdAt']) class Order { @ManyToOne(() => Customer) customer: Customer; }`,
    ),
    at(
      postgres,
      `${TYPEORM}@Entity() @Index('by_customer', (order) => [order.customer]) class Order { @ManyToOne(() => Customer) customer: Customer; }`,
    ),
    at(
      postgres,
      `${TYPEORM}@Entity() @Unique(['customerId', 'number']) class Order { @ManyToOne(() => Customer) customer: Customer; }`,
    ),
    at(
      postgres,
      `${TYPEORM}@Entity() class Order { @ManyToOne(() => Customer) @JoinColumn({ name: 'customer_id' }) customer: Customer; @Index() @Column({ name: 'customer_id' }) customerKey: number; }`,
    ),
    at(
      postgres,
      `${TYPEORM}@Entity() class Line { @PrimaryColumn() orderId: number; @ManyToOne(() => Order) order: Order; }`,
    ),
    at(
      postgres,
      `${TYPEORM}@Entity() class Order { @ManyToOne(() => Customer, { createForeignKeyConstraints: false }) customer: Customer; }`,
    ),
    at(
      postgres,
      `${TYPEORM}@Entity() class Profile { @OneToOne(() => User) @JoinColumn() user: User; }`,
    ),
    at(
      postgres,
      `${MIKRO}@Entity() class Book { @ManyToOne(() => Author, { index: true }) author!: Author; }`,
    ),
    at(
      postgres,
      `${MIKRO}@Entity() class Book { @ManyToOne({ entity: () => Author, index: 'book_author' }) author!: Author; }`,
    ),
    at(
      postgres,
      `${MIKRO}@Entity() @Index({ properties: ['author', 'title'] }) class Book { @ManyToOne(() => Author) author!: Author; }`,
    ),
    at(
      postgres,
      `${MIKRO}@Entity() @Unique({ properties: 'author' }) class Book { @ManyToOne(() => Author) author!: Author; }`,
    ),
    at(
      postgres,
      `${MIKRO}@Entity() class Book { @PrimaryKey() @ManyToOne(() => Author) author!: Author; }`,
    ),
    at(
      postgres,
      `${DRIZZLE}export const lines = pgTable('lines', { orderId: integer('order_id').references(() => orders.id) }, (table) => [index('lines_order').on(table.orderId, table.id)]);`,
    ),
    at(
      postgres,
      `${DRIZZLE}export const lines = pgTable('lines', { orderId: integer('order_id').references(() => orders.id) }, (t) => ({ byOrder: uniqueIndex().on(t.orderId) }));`,
    ),
    at(
      postgres,
      `${DRIZZLE}export const lines = pgTable('lines', { orderId: integer('order_id').references(() => orders.id), position: integer('position') }, (t) => [primaryKey({ columns: [t.orderId, t.position] })]);`,
    ),
    at(
      postgres,
      `${DRIZZLE}export const lines = mysqlTable('lines', { orderId: integer('order_id').references(() => orders.id) });`,
    ),
    at(
      postgres,
      'class Order { @ManyToOne(() => Customer) customer; }\nfunction ManyToOne() { return () => undefined; }',
    ),
    at(
      postgres,
      `${TYPEORM}@Entity() class Order { @ManyToOne(() => Customer) customer: Customer; @Column({ unique: true }) customerId: number; }`,
    ),
    at(
      postgres,
      `${TYPEORM}@Entity() @Index(['customer_id']) class Order { @ManyToOne(() => Customer) @JoinColumn({ name: 'customer_id' }) customer: Customer; }`,
    ),
    at(
      postgres,
      `${TYPEORM}@ViewEntity() class OrderView { @ManyToOne(() => Customer) customer: Customer; }`,
    ),
    at(
      postgres,
      `${MIKRO}@Entity() class Book { @Index() @ManyToOne(() => Author) author!: Author; }`,
    ),
    at(
      postgres,
      `${MIKRO}@Entity() class Book { @Unique() @ManyToOne(() => Author) author!: Author; }`,
    ),
    at(
      postgres,
      `${MIKRO}@Entity() class Book { @ManyToOne(() => Author, { unique: true }) author!: Author; }`,
    ),
    at(
      postgres,
      `${MIKRO}@Entity() class Book { @ManyToOne(() => Author, { createForeignKeyConstraint: false }) author!: Author; }`,
    ),
    at(
      postgres,
      `${MIKRO}@Entity() class Book { @ManyToOne(() => Author, { persist: false }) author!: Author; }`,
    ),
    at(
      postgres,
      `${DRIZZLE}export const lines = pgTable('lines', { orderId: integer('order_id').references(() => orders.id).unique() });`,
    ),
    at(
      postgres,
      `${DRIZZLE}export const lines = pgTable('lines', { orderId: integer('order_id').references(() => orders.id) }, (t) => [unique().on(t.orderId)]);`,
    ),
    at(
      postgres,
      `${DRIZZLE}export const lines = pgTable('lines', { orderId: integer('order_id') }, (t) => [foreignKey({ columns: [t.orderId], foreignColumns: [orders.id] }), index().on(t.orderId)]);`,
    ),
    at(
      postgres,
      `${DRIZZLE}export const lines = pgTable('lines', { orderId: integer('order_id').references(() => orders.id) }, (t) => { return [index().on(t.orderId.asc())]; });`,
    ),
    at(
      postgres,
      `${DRIZZLE}export const lines = pgTable('lines', { orderId: integer('order_id').references(() => orders.id) }, ({ orderId }) => [index().using('btree', orderId.desc())]);`,
    ),
    at(
      postgres,
      `${MIKRO}import { EntitySchema } from '@mikro-orm/core';\nexport const Book = new EntitySchema({ name: 'Book', properties: { author: { kind: 'm:1', entity: 'Author' } } });`,
    ),
    at(migrated, ORDER),
    at(deeplyMigrated, ORDER),
    at(migrated, LINES),
    at(mysql, ORDER),
    at(sqlite, BOOK),
    at(mysql, LINES),
    at(path.join(monorepo, 'packages/db'), ORDER),
  ],
  invalid: [
    suggested('TypeORM', 'customer', typeormSuggestion(ORDER)),
    suggested(
      'TypeORM',
      'customer',
      typeormSuggestion(
        `${TYPEORM}@Entity() @Index(['createdAt', 'customer']) class Order { @ManyToOne(() => Customer) customer: Customer; }`,
      ),
    ),
    suggested(
      'TypeORM',
      'customer',
      typeormSuggestion(
        `${TYPEORM}@Entity() class Order { @ManyToOne(() => Customer) @JoinColumn({ name: 'customer_id' }) customer: Customer; @Column() customerId: number; }`,
      ),
    ),
    suggested(
      'TypeORM',
      'customer',
      typeormSuggestion(
        `${TYPEORM}@Entity() class Order { @PrimaryColumn() number: number; @PrimaryColumn() customerId: number; @ManyToOne(() => Customer) customer: Customer; }`,
      ),
    ),
    suggested(
      'TypeORM',
      'customer',
      typeormSuggestion(
        `${TYPEORM}@Entity() @Index(['customer'], { where: '"archived" = false' }) class Order { @ManyToOne(() => Customer) customer: Customer; }`,
      ),
    ),
    suggested(
      'TypeORM',
      'customer',
      typeormSuggestion(
        `${TYPEORM}export const Order = @Entity() class { @ManyToOne(() => Customer) customer: Customer; };`,
      ),
    ),
    suggested(
      'MikroORM',
      'author',
      mikroSuggestion(
        BOOK,
        '@ManyToOne(() => Author)',
        '@ManyToOne(() => Author, { index: true })',
      ),
    ),
    suggested(
      'MikroORM',
      'author',
      mikroSuggestion(
        BOOK,
        '@ManyToOne(() => Author)',
        '@ManyToOne(() => Author, { index: true })',
      ),
      mssql,
    ),
    suggested(
      'MikroORM',
      'shelf',
      mikroSuggestion(
        `${MIKRO}@Entity() class Placement { @ManyToOne(() => Book, { primary: true }) book!: Book; @ManyToOne(() => Shelf, { primary: true }) shelf!: Shelf; }`,
        '@ManyToOne(() => Shelf, { primary: true })',
        '@ManyToOne(() => Shelf, { primary: true, index: true })',
      ),
    ),
    suggested(
      'MikroORM',
      'author',
      mikroSuggestion(
        `${MIKRO}@Entity() @Index({ properties: ['title', 'author'] }) class Book { @ManyToOne(() => Author) author!: Author; }`,
        '@ManyToOne(() => Author)',
        '@ManyToOne(() => Author, { index: true })',
      ),
    ),
    ...[
      order("@Index([, 'customer'])", RELATION),
      order('@Index((o) => [])', RELATION),
      order('@Index((o) => ({ number: 1 }))', RELATION),
    ].map((code) => suggested('TypeORM', 'customer', typeormSuggestion(code))),
    at(broken, ORDER, [{ messageId: 'TypeORM', data: { property: 'customer', columns: '' } }]),
    suggested('TypeORM', 'customer', {
      code: order('', `@sealed ${RELATION}`),
      output: order('', `@Index() @sealed ${RELATION}`),
    }),
    drizzle('orderId', LINES),
    drizzle(
      'orderId',
      `${DRIZZLE}export const lines = pgTable('lines', (c) => ({ orderId: c.integer('order_id').references(() => orders.id) }));`,
    ),
    drizzle(
      'orderId',
      `${DRIZZLE}export const lines = pg.pgTable('lines', { orderId: integer('order_id').references(() => orders.id) });`,
    ),
    drizzle(
      'orderId',
      `${DRIZZLE}const shop = pgSchema('shop');\nexport const lines = shop.table('lines', { orderId: integer('order_id').references(() => orders.id) });`,
    ),
    drizzle(
      'orderId',
      `${DRIZZLE}const table = pgTableCreator((name) => \`shop_\${name}\`);\nexport const lines = table('lines', { orderId: integer('order_id').references(() => orders.id) });`,
    ),
    drizzle(
      'orderId',
      `${DRIZZLE}export const lines = pgTable('lines', { orderId: integer('order_id').references(() => orders.id) }, (t) => [index().on(t.orderId).where(sql\`true\`)]);`,
    ),
    drizzle(
      'orderId',
      `${DRIZZLE}export const lines = pgTable('lines', { orderId: integer('order_id').references(() => orders.id), id: integer('id') }, (t) => [index().on(t.id, t.orderId)]);`,
    ),
    ...[
      '(t) => {}',
      '() => [index().on(orderId)]',
      '(t) => [index().on(other.orderId)]',
      '({ ...columns }) => [index().on(columns.orderId)]',
      '({ orderId }) => [index().on(sql`lower(${orderId})`)]',
      "(t) => [index('lines_order')]",
      '(t) => [shared, check("positive", sql`x`)]',
      '(t) => [primaryKey({ columns: [, t.orderId] })]',
    ].map((config) => drizzle('orderId', extra(config))),
    drizzle(
      'orderId',
      `import pgTable from 'drizzle-orm/pg-core';\nexport const lines = pgTable('lines', { ${COLUMN} });`,
    ),
    drizzle('orderId', extra("(t) => [index.call(null, 'lines_order').on(t.orderId)]")),
    drizzle(
      'orderId',
      `import table from 'drizzle-orm/pg-core';\nexport const lines = table.pgTable('lines', { ${COLUMN} });`,
    ),
    drizzle(
      'orderId, shopId',
      `${DRIZZLE}export const lines = pgTable('lines', { orderId: integer('order_id'), shopId: integer('shop_id') }, (t) => [foreignKey({ columns: [t.orderId, t.shopId], foreignColumns: [orders.id, orders.shopId] }), index().on(t.shopId)]);`,
    ),
  ],
});

it('refuses to write a fixture file outside the project', () => {
  expect(() => schemaProject({ '../outside.ts': '' })).toThrow(
    new RangeError('../outside.ts is outside the project'),
  );
});

tester.run('no-unindexed-foreign-key: a relation named with several words', rule, {
  valid: [
    at(
      postgres,
      `${MIKRO}@Entity() class Book { @ManyToOne(() => Author) mainAuthor!: Author; @Property({ fieldName: 'main_author_id', index: true }) writer!: number; }`,
    ),
  ],
  invalid: [],
});
