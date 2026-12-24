import { typedIoProject } from '../../../test-support/projects/typed-io-project.mts';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-loaded-rows-saved-back.mts';

const STORE = [
  "import { Entity, Column, Model, OneToMany } from 'typeorm';",
  'declare function BeforeUpdate(): MethodDecorator;',
  'declare function VersionColumn(): PropertyDecorator;',
  'declare function EventSubscriber(): ClassDecorator;',
  '@Entity() export class Order { @Column() status = ""; @Column() total = 0; get label() { return this.status; } }',
  '@Entity() export class Audited { @Column() status = ""; @BeforeUpdate() touch() {} }',
  '@Entity() export class Versioned { @Column() status = ""; @VersionColumn() version = 0; }',
  '@Entity() export class Watched { @Column() status = ""; }',
  '@Entity() export class Followed { @Column() status = ""; }',
  'interface EntitySubscriberInterface { listenTo(): unknown }',
  'export class FollowedSubscriber implements EntitySubscriberInterface { listenTo() { return Followed; } beforeUpdate() {} }',
  '@EventSubscriber() export class WatchedSubscriber { listenTo() { return Watched; } beforeUpdate() {} }',
  '@Entity() export class Parent { @Column() status = ""; @OneToMany(() => Order, (order: Order) => order, { cascade: true }) items!: Order[]; }',
  'export declare class MikroManager {',
  '  find<T>(entity: new () => T, where?: object): Promise<T[]>;',
  '  flush(): Promise<void>;',
  '  removeAndFlush(entity: unknown): Promise<void>;',
  '  nativeUpdate(entity: unknown, where: object, data: object): Promise<number>;',
  '}',
  '@Entity() export class HookAdded { @Column() status = ""; }',
  '@Entity() export class BeforeHooked { @Column() status = ""; }',
  '@Entity() export class Initialised { @Column() status = ""; }',
  '@Entity() export class InitPlain { @Column() status = ""; }',
  '@Entity() export class Listed { @Column() status = ""; }',
  '@Entity() export class Factoried { @Column() status = ""; }',
  '@Entity() export class Opted { @Column({ version: true }) status = ""; }',
  '@Entity() export class Unopted { @Column({ version: false, cascade: false }) status = ""; @Column({ ...{} }) note = ""; @Transient note2 = ""; }',
  'declare const Transient: PropertyDecorator;',
  'declare const registry: Record<string, unknown>;',
  'declare const HookAddedModel: { addHook(name: string): void };',
  'export function register(anyHook: any) {',
  '  anyHook.HookAdded; HookAdded.addHook("x"); BeforeHooked.beforeCreate(1);',
  '  Initialised.init({}, { hooks: {} }); InitPlain.init({}, { tableName: "a" }); registry.beforeAll.call(1);',
  '}',
  '@(registry.tag as any) @EventSubscriber() export class ListSubscriber {',
  '  getSubscribedEntities() { const make = () => { return Factoried; }; return [Listed, "x"]; }',
  '}',
].join('\n');

const GLOBAL_STORE = [
  "import { Entity, Column } from 'typeorm';",
  'declare function EventSubscriber(): ClassDecorator;',
  '@Entity() export class Order { @Column() status = ""; }',
  '@EventSubscriber() export class AllSubscriber { beforeRemove() {} }',
].join('\n');

const everywhere = typedIoProject('rows-saved-back-global', GLOBAL_STORE);

everywhere.tester.run('no-loaded-rows-saved-back with a subscriber for every entity', rule, {
  valid: [
    everywhere.typed(
      "import { Repository } from 'typeorm';\nimport { Order } from './store';\ndeclare const orderRepo: Repository<Order>;\nexport async function run() { const rows = await orderRepo.find(); await orderRepo.remove(rows); }",
    ),
  ],
  invalid: [],
});

const { tester, typed } = typedIoProject('rows-saved-back', STORE, {
  'sequelize-store.ts':
    "import { Model } from 'sequelize';\nexport class Account extends Model { declare status: string; static findAll(options?: object): Promise<Account[]> { return Promise.resolve([]); } }",
});

const HEADER = [
  "import { Repository } from 'typeorm';",
  "import type { EntityManager as Unused } from '@mikro-orm/core';",
  "import { PrismaClient } from '@prisma/client';",
  "import { Account } from './sequelize-store';",
  "import { Order, Audited, Versioned, Watched, Parent, MikroManager } from './store';",
  "import { HookAdded, BeforeHooked, Initialised, InitPlain, Listed, Factoried, Followed, Opted, Unopted } from './store';",
  'declare const addedRepo: Repository<HookAdded>;',
  'declare const beforeRepo: Repository<BeforeHooked>;',
  'declare const initialisedRepo: Repository<Initialised>;',
  'declare const initPlainRepo: Repository<InitPlain>;',
  'declare const listedRepo: Repository<Listed>;',
  'declare const factoriedRepo: Repository<Factoried>;',
  'declare const optedRepo: Repository<Opted>;',
  'declare const unoptedRepo: Repository<Unopted>;',
  'declare const factory: () => (ids: string[]) => Promise<void>;',
  'declare function persist(rows: unknown): Promise<void>;',
  'declare function destroy(ids: string[]): Promise<void>;',
  'declare const orderRepo: Repository<Order>;',
  'declare const auditedRepo: Repository<Audited>;',
  'declare const versionedRepo: Repository<Versioned>;',
  'declare const watchedRepo: Repository<Watched>;',
  'declare const followedRepo: Repository<Followed>;',
  'declare const looseRepo: Repository<any>;',
  'declare const parentRepo: Repository<Parent>;',
  'declare const tokenRepo: Repository<Order>;',
  'declare const em: MikroManager;',
  'declare const prisma: PrismaClient;',
  'declare const cutoff: Date;',
  'declare const bus: { emit(name: string): void };',
  'declare function nextStatus(order: Order): string;',
  '',
].join('\n');

const inRun = (body: string) => typed(`${HEADER}export async function run() { ${body} }`);
const bad = (body: string, messageId: string) => ({ ...inRun(body), errors: [{ messageId }] });

const removed = (repo: string) => `const rows = await ${repo}.find(); await ${repo}.remove(rows);`;
const expired = (value: string) =>
  `const stale = await orderRepo.find(); for (const order of stale) { order.status = ${value}; } await orderRepo.save(stale);`;

const LOAD = 'const stale = await orderRepo.find({ where: { status: "pending" } });';

tester.run('no-loaded-rows-saved-back', rule, {
  valid: [
    'const value = await load(); await save(value);',
    'const value = await 1; await save(value);',
    'const rows = await parentRepo.find(); await parentRepo.remove(rows);',
    'const rows = await parentRepo.find(); for (const row of rows) { row.status = "x"; } await parentRepo.save(rows);',
    'const rows = await orderRepo.find(); await tokenRepo.delete(rows.map((row) => row.status));',
    'const rows = await prisma.order.findMany({ where: { id: "a" } }); await prisma.user.deleteMany({ where: { id: { in: rows.map((row) => row.id) } } });',
    `${LOAD} for (const order of stale) { order.status = nextStatus(order); } await orderRepo.save(stale);`,
    `${LOAD} for (const order of stale) { order.total = order.total + 1; } await orderRepo.save(stale);`,
    `${LOAD} for (const order of stale) { order.status = "expired"; bus.emit("expired"); } await orderRepo.save(stale);`,
    `${LOAD} for (const order of stale) { order.status += "x"; } await orderRepo.save(stale);`,
    `${LOAD} stale.forEach((order) => { order.status = nextStatus(order); }); await orderRepo.save(stale);`,
    `${LOAD} for (const order of stale) { order.status = "expired"; } await orderRepo.save(stale); return stale;`,
    `${LOAD} for (const order of stale) { order.status = "expired"; await orderRepo.save(order); }`,
    `${LOAD} for (const order of stale) { order.status = "expired"; }`,
    `const stale = await orderRepo.find({ take: 10 }); for (const order of stale) { order.status = "expired"; } await orderRepo.save(stale);`,
    'const stale = await auditedRepo.find(); for (const row of stale) { row.status = "expired"; } await auditedRepo.save(stale);',
    'const stale = await versionedRepo.find(); for (const row of stale) { row.status = "expired"; } await versionedRepo.save(stale);',
    'const stale = await watchedRepo.find(); for (const row of stale) { row.status = "expired"; } await watchedRepo.save(stale);',
    'const stale = await looseRepo.find(); for (const row of stale) { row.status = "expired"; } await looseRepo.save(stale);',
    'const stale = await auditedRepo.find(); await auditedRepo.remove(stale);',
    'const stale = await watchedRepo.find(); await watchedRepo.delete(stale.map((row) => row.status));',
    'const stale = await followedRepo.find(); for (const row of stale) { row.status = "expired"; } await followedRepo.save(stale);',
    'const rows = await (orderRepo.find() as Promise<Order[]>); await orderRepo.remove(rows);',
    'const extra = {}; const rows = await orderRepo.find({ ...extra, select: ["status"] }); await orderRepo.remove(rows);',
    'const stale = await auditedRepo.find(); await auditedRepo.delete(stale.map((row) => row.status));',
    `${LOAD} await orderRepo.remove(stale); return stale.length;`,
    `${LOAD} await orderRepo.delete(stale.map((order) => ({ id: order.status, label: order.total })));`,
    `${LOAD} await orderRepo.delete(stale.map((order) => order.status.trim()));`,
    'const rows = await orderRepo.find({ select: { status: true } }); await orderRepo.delete(rows.map((row) => row.status));',
    'const rows = await prisma.order.findMany({ select: { id: true } }); await prisma.order.deleteMany({ where: { id: { in: rows.map((row) => row.id) } } });',
    'const rows = await em.find(Order, {}); for (const row of rows) { row.status = nextStatus(row); } await em.flush();',
    'const rows = await em.find(Audited, {}); for (const row of rows) { row.status = "x"; } await em.flush();',
    'const rows = await em.find(Order, {}); for (const row of rows) { row.status = "x"; }',
    'const rows = await Account.findAll(); for (const row of rows) { row.status = row.status.trim(); } await Account.bulkCreate(rows, { updateOnDuplicate: ["status"] });',
    'const rows = await Account.findAll(); for (const row of rows) { row.status = "x"; } await Account.bulkCreate(rows);',
    'const rows = await prisma.order.findMany({ where: { id: { in: [] } } }); await prisma.order.deleteMany({ where: { id: { in: [...rows] } } });',
    ...['addedRepo', 'beforeRepo', 'initialisedRepo', 'listedRepo', 'optedRepo'].map(removed),
    ...[
      '{ [order.status]: 1 }',
      '{ ...order }',
      '[1, , 2]',
      'new Money(1)',
      'performance.now()',
      'Math.now()',
      'order.label',
      '() => 1',
      '`x-${order.status}`',
      '!order.status',
      'order.total + 1',
      'order.total > 0 ? 1 : 2',
    ].map(expired),
    'const rows = await orderRepo.find();',
    `${LOAD} for (const { status } of stale) { bus.emit(status); } await orderRepo.save(stale);`,
    `let last; ${LOAD} for (last of stale) { bus.emit("seen"); } await orderRepo.save(stale);`,
    `${LOAD} stale.forEach(touch); await orderRepo.save(stale);`,
    `${LOAD} stale.forEach(({ status }) => bus.emit(status)); await orderRepo.save(stale);`,
    `${LOAD} stale.map((order) => order.status); stale.forEach((order) => { order.status = "x"; }); await orderRepo.save(stale);`,
    `${LOAD} if (cutoff) { bus.emit(String(stale.length)); } await orderRepo.remove(stale);`,
    'const [first] = await orderRepo.find(); await orderRepo.remove(first);',
    'let stale = await orderRepo.find(); stale = []; await orderRepo.remove(stale);',
    `${LOAD} await persist(stale);`,
    `${LOAD} await destroy(stale.map((order) => order.status));`,
    `${LOAD} await factory()(stale.map((order) => order.status));`,
    `${LOAD} await orderRepo.delete([[[[[[[[stale.map((order) => order.status)]]]]]]]]);`,
  ].map(inRun),
  invalid: [
    ...['initPlainRepo', 'factoriedRepo', 'unoptedRepo'].map((repo) =>
      bad(removed(repo), 'delete'),
    ),
    ...[
      '"expired"',
      'cutoff',
      'new Date()',
      'new Date(cutoff)',
      'cutoff.label',
      'this.label',
      '`x-${cutoff.label}`',
      '[1, cutoff]',
      '{ at: cutoff, count: 1 }',
      '-1',
      'cutoff ?? undefined',
      'cutoff ? 1 : 2',
    ].map((value) => bad(expired(value), 'update')),
    bad(
      `${LOAD} for (const order of stale) { order.status = "expired"; } await orderRepo.save(stale);`,
      'update',
    ),
    bad(
      `${LOAD} for (const order of stale) order.status = "expired"; await orderRepo.save(stale);`,
      'update',
    ),
    bad(
      `${LOAD} for (const order of stale) { order.status = "expired"; order.total = 0; } await orderRepo.save(stale);`,
      'update',
    ),
    bad(
      `${LOAD} for (const order of stale) { order.status = "expired"; order.total = 0; } await orderRepo.save(stale, { chunk: 50 });`,
      'update',
    ),
    bad(
      `${LOAD} stale.forEach((order) => { order.status = "expired"; }); await orderRepo.save(stale);`,
      'update',
    ),
    bad(
      `${LOAD} stale.forEach((order) => (order.status = "expired")); await orderRepo.save(stale);`,
      'update',
    ),
    bad(
      `${LOAD} for (const order of stale) { order.status = "expired"; order.total = Date.now(); } await orderRepo.save(stale);`,
      'update',
    ),
    bad(
      'const stale = await orderRepo.findBy({ status: "pending" }); for (const order of stale) { order.status = "expired"; } await orderRepo.save(stale);',
      'update',
    ),
    bad(
      'const stale = await orderRepo.createQueryBuilder("o").where("o.total > 1").getMany(); for (const order of stale) { order.status = "expired"; } await orderRepo.save(stale);',
      'update',
    ),
    bad(
      'const stale = await Account.findAll({ where: { status: "pending" } }); for (const row of stale) { row.status = "expired"; } await Account.bulkCreate(stale, { updateOnDuplicate: ["status"] });',
      'update',
    ),
    bad(
      'const stale = await em.find(Order, { status: "pending" }); for (const order of stale) { order.status = "expired"; } await em.flush();',
      'update',
    ),
    bad(
      'const stale = await em.find(Order, { status: "pending" }); stale.forEach((order) => { order.status = "expired"; }); await em.flush();',
      'update',
    ),
    bad(`${LOAD} await orderRepo.remove(stale);`, 'delete'),
    bad(`${LOAD} await orderRepo.softRemove(stale);`, 'delete'),
    bad('const stale = await em.find(Order, {}); await em.removeAndFlush(stale);', 'delete'),
    bad(`${LOAD} await orderRepo.delete(stale.map((order) => order.status));`, 'delete'),
    bad(
      `${LOAD} const ids = stale.map((order) => order.status); await orderRepo.delete(ids);`,
      'delete',
    ),
    bad(
      `${LOAD} await orderRepo.update(stale.map(({ status }) => status), { total: 0 });`,
      'update',
    ),
    bad(
      'const rows = await prisma.order.findMany({ where: { id: { in: [] } } }); await prisma.order.deleteMany({ where: { id: { in: rows.map((row) => row.id) } } });',
      'delete',
    ),
    bad(
      'const rows = await prisma.order.findMany({ where: { id: { in: [] } } }); const ids = rows.map((row) => row.id); await prisma.order.updateMany({ where: { id: { in: ids } }, data: { id: "x" } });',
      'update',
    ),
    bad(
      'const rows = await Account.findAll({ where: { status: "old" } }); await Account.destroy({ where: { status: rows.map((row) => row.status) } });',
      'delete',
    ),
  ],
});

const drizzle = (body: string) =>
  typed(
    `import { eq, inArray } from "drizzle-orm";\nexport async function run(db, orders) { ${body} }`,
  );

tester.run('no-loaded-rows-saved-back with drizzle', rule, {
  valid: [
    drizzle(
      'const rows = await db.select().from(orders); await db.delete(tokens).where(inArray(tokens.id, rows.map((row) => row.id)));',
    ),
    drizzle(
      'const rows = await db.select({ id: orders.id }).from(orders); await db.delete(orders).where(inArray(orders.id, rows.map((row) => row.id)));',
    ),
    drizzle(
      'const rows = await db.select().from(orders); await db.insert(orders).values(rows.map((row) => row.id));',
    ),
    drizzle(
      'const rows = await db.select().from(orders); await store.deleteMany(rows.map((row) => row.id));',
    ),
    drizzle(
      'const rows = await db.select().from(orders); await db.delete(orders).where(inArray(orders.id, rows.map((row) => row.id)));\nreturn rows;',
    ),
  ],
  invalid: [
    {
      ...drizzle(
        'const rows = await db.select().from(orders).where(eq(orders.status, "old")); await db.delete(orders).where(inArray(orders.id, rows.map((row) => row.id)));',
      ),
      errors: [{ messageId: 'delete' }],
    },
    {
      ...drizzle(
        'const rows = await db.select().from(orders).where(eq(orders.status, "old")); await db.update(orders).set({ status: "x" }).where(inArray(orders.id, rows.map((row) => row.id)));',
      ),
      errors: [{ messageId: 'update' }],
    },
  ],
});

typescriptRuleTester().run('no-loaded-rows-saved-back without types', rule, {
  valid: [],
  invalid: [
    {
      code: 'const rows = await prisma.order.findMany({ where: { id: { in: [] } } }); await prisma.order.deleteMany({ where: { id: { in: rows.map((row) => row.id) } } });',
      errors: [{ messageId: 'delete' }],
    },
  ],
});
