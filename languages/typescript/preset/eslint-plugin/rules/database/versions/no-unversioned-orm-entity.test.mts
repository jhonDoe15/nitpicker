import path from 'node:path';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { typedIoProject } from '../../../test-support/projects/typed-io-project.mts';

const STORE = [
  "import { Entity, Column } from 'typeorm';",
  'declare function VersionColumn(): PropertyDecorator;',
  '@Entity() export class Plain { @Column() balance = 0; }',
  '@Entity() export class Locked { @Column() balance = 0; @VersionColumn() version = 0; }',
  '@Entity() export class Child extends Locked { @Column() note = ""; }',
  'export class NotMapped { balance = 0; }',
].join('\n');

const MIKRO = [
  "import '@mikro-orm/core';",
  'declare function Entity(): ClassDecorator;',
  'declare function Property(options?: object): PropertyDecorator;',
  '@Entity() export class Ledger { @Property() total = 0; }',
  '@Entity() export class Booked { @Property() total = 0; @Property({ version: true }) version = 0; }',
].join('\n');

const SEQUELIZE = [
  "import { Model } from 'sequelize';",
  'declare const sequelize: object;',
  'export class Invoice extends Model { declare total: number; }',
  'Invoice.init({}, { sequelize });',
  'export class Receipt extends Model { declare total: number; }',
  'Receipt.init({}, { sequelize, version: true });',
  'export class Voucher extends Model { declare total: number; }',
  'Voucher.init({}, { sequelize, tableName: "vouchers", version: false });',
].join('\n');

const DECORATED_SEQUELIZE = [
  "import { Model } from 'sequelize-typescript';",
  'declare function Table(options?: object): ClassDecorator;',
  '@Table({}) export class Parcel extends Model { declare total: number; }',
  '@Table({ version: true }) export class Crate extends Model { declare total: number; }',
  'export class Draft { total = 0; }',
].join('\n');

const NEWER = 'newer/run.ts';
const inNewer = (entity: string) =>
  `import { ${entity} } from '../store';\ndeclare const repo: { findOne(id: number): Promise<${entity} | null>; save(row: unknown): Promise<unknown> };\nexport async function run() { const row = await repo.findOne(1); row!.balance = 1; await repo.save(row); }`;

const { tester, typed } = typedIoProject('unversioned-entity', STORE, {
  'newer/node_modules/typeorm/package.json': '{ "name": "typeorm", "version": "2.0.0" }',
  [NEWER]: inNewer('Locked'),
  'table-store.ts': DECORATED_SEQUELIZE,
  'mikro-store.ts': MIKRO,
  'sequelize-store.ts': SEQUELIZE,
});

const HEADER = [
  "import { Plain, Locked, Child, NotMapped } from './store';",
  "import { Ledger, Booked } from './mikro-store';",
  "import { Invoice, Receipt } from './sequelize-store';",
  "import { Parcel, Crate, Draft } from './table-store';",
  'declare function repo<T>(): { findOne(id: number): Promise<T | null>; find(): Promise<T[]>; save(row: unknown): Promise<unknown> };',
  'declare function locked<T>(): { findOne(options: object): Promise<T | null>; save(row: unknown): Promise<unknown> };',
  'declare const em: { flush(): Promise<void>; findOne<T>(entity: new () => T, id: number): Promise<T | null> };',
  '',
].join('\n');

const inRun = (body: string) => typed(`${HEADER}export async function run() { ${body} }`);
const bad = (body: string, messageId: string, entity: string) => ({
  ...inRun(body),
  errors: [{ messageId, data: { entity } }],
});

const newer = (entity: string) => ({
  filename: path.join(path.dirname(typed('export {};').filename ?? ''), NEWER),
  code: inNewer(entity),
});

tester.run('no-unversioned-orm-entity', {
  valid: [
    newer('Locked'),
    inRun(
      'const row = await repo<Plain>()[pick()](1); row!.balance = 1; await repo<Plain>().save(row);',
    ),
    inRun(
      'const load = async (): Promise<Plain> => new Plain(); const row = await load(); row.balance = 1; await repo<Plain>().save(row);',
    ),
    inRun(
      'const row = await repo<Crate>().findOne(1); row!.total = 1; await repo<Crate>().save(row);',
    ),
    inRun(
      'const row = await repo<Draft>().findOne(1); row!.total = 1; await repo<Draft>().save(row);',
    ),
    inRun('const row = await repo<Plain>().findOne(1); row!.balance = 1; await row![pick()]();'),
    inRun(
      "const row = await locked<Plain>().findOne({ where: { id: 1 }, lock: { mode: 'pessimistic_write' } }); row!.balance = 1; await locked<Plain>().save(row);",
    ),
    inRun(
      'const row = await locked<Invoice>().findOne({ where: { id: 1 }, lock: true }); row!.total = 1; await row!.save();',
    ),
    inRun(
      'const row = await em.findOne(Ledger, 1, { lockMode: 4 }); row!.total = 2; await em.flush();',
    ),
    inRun(
      "const row = await locked<Locked>().findOne({ where: { id: 1 }, lock: { mode: 'pessimistic_write' } }); row!.balance = 1; await locked<Locked>().save(row);",
    ),
    inRun(
      'const row = await repo<Plain>().findOne(1); row!.balance = 1; await em.flush(); return row;',
    ),
    inRun('const row = await repo<Plain>().findOne(1); return row!.balance;'),
    inRun('const row = await repo<Plain>().findOne(1); row!.balance = 1; return row;'),
    inRun('await repo<Plain>().save({ balance: 1 });'),
    inRun('const rows = await repo<Plain>().find(); return rows.length;'),
    inRun(
      'const row = await repo<NotMapped>().findOne(1); row!.balance = 1; await repo<NotMapped>().save(row);',
    ),
    inRun('const row = await em.findOne(Booked, 1); row!.total = 1; await em.flush();'),
    inRun('const row = await Receipt.findByPk(1); row.total = 1; await row.save();'),
    inRun(
      'const row = await repo<any>().findOne(1); row.balance = 1; await repo<any>().save(row);',
    ),
  ],
  invalid: [
    { ...newer('Plain'), errors: [{ messageId: 'typeorm', data: { entity: 'Plain' } }] },
    bad(
      'const row = await repo<Locked>().findOne(1); row!.balance = 1; await repo<Locked>().save(row);',
      'typeorm',
      'Locked',
    ),
    bad(
      'const row = await repo<Child>().findOne(1); row!.balance = 1; await repo<Child>().save(row);',
      'typeorm',
      'Child',
    ),
    bad(
      "const row = await locked<Locked>().findOne({ where: { id: 1 }, lock: { mode: 'optimistic', version: 1 } }); row!.balance = 1; await locked<Locked>().save(row);",
      'typeorm',
      'Locked',
    ),
    bad(
      'const row = await repo<Parcel>().findOne(1); row!.total = 1; await repo<Parcel>().save(row);',
      'sequelize',
      'Parcel',
    ),
    bad(
      'const row = await locked<Plain>().findOne({ [Math.random()]: 1, 2: 3 }); row!.balance = 1; await locked<Plain>().save(row);',
      'typeorm',
      'Plain',
    ),
    bad(
      'const row = await repo<Plain>().findOne(1); row!.balance += 1; await repo<Plain>().save(row);',
      'typeorm',
      'Plain',
    ),
    bad(
      'const rows = await repo<Plain>().find(); for (const row of rows) { row.balance = 0; } await repo<Plain>().save(rows);',
      'typeorm',
      'Plain',
    ),
    bad(
      'const row = await em.findOne(Ledger, 1); row!.total = 2; await em.flush();',
      'mikro',
      'Ledger',
    ),
    bad(
      'const row = await repo<Invoice>().findOne(1); row!.total = 2; await row!.save();',
      'sequelize',
      'Invoice',
    ),
  ],
});

typescriptRuleTester().run('no-unversioned-orm-entity without types', {
  valid: [
    {
      code: 'async function run() { const row = await repo.findOne(1); row.balance = 1; await repo.save(row); }',
    },
  ],
  invalid: [],
});
