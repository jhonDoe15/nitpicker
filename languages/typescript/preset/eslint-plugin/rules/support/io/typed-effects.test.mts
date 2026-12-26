import { effects, effectsProbe } from './test-support/effects-probe.mts';
import { rule as noUnsafeRetry } from '../../writes/no-retry-without-idempotency.mts';
import { IO_PACKAGES } from '../../../test-support/projects/io-packages.mts';
import { typedIoProject } from '../../../test-support/projects/typed-io-project.mts';

const PACKAGES = {
  ...IO_PACKAGES,
  '@types/mysql': 'export declare function query(sql: string): Promise<void>;',
  mysql2: 'export declare function maybe(): Promise<void> | undefined;',
  'better-sqlite3': [
    'export declare class Database {',
    '  prepare(sql: string): { run(): void };',
    '  backup(file: string): Promise<void>;',
    '  close(): void;',
    '}',
  ].join('\n'),
  'drizzle-orm': 'export declare const sql: { raw(text: string): Promise<void> };',
};

const STORE = [
  "import { Pool } from 'pg';",
  'export const pool = new Pool();',
  'export declare function register(work: () => unknown): void;',
  'export async function inPromise() {',
  '  return new Promise((done) => { void pool.query("select 1").then(done); });',
  '}',
  'export async function invoked() { (() => { void pool.query("select 1"); })(); }',
  'export async function mapped(ids: string[]) { ids.map(((id) => pool.query(id))); }',
  'export async function registered() { register(() => pool.query("select 1")); }',
  'export async function keyed(table: ((work: () => unknown) => void)[]) {',
  '  table[0]?.(() => pool.query("select 1"));',
  '}',
  'export async function declares() {',
  '  class Later { run() { return pool.query("select 1"); } }',
  '  return Later;',
  '}',
  'export function one() { return pool.query("select 1"); }',
  'export function two() { return one(); }',
  'export function three() { return two(); }',
  'export function four() { return three(); }',
  'export function five() { return four(); }',
].join('\n');

const { tester, typed } = typedIoProject('effects-probe', STORE, {}, PACKAGES);

const HEADER = [
  "import * as store from './store';",
  "import knex from 'knex';",
  "import { query as mysqlQuery } from 'mysql';",
  "import { maybe } from 'mysql2';",
  "import { Database } from 'better-sqlite3';",
  "import { SQSClient, ReceiveMessageCommand } from '@aws-sdk/client-sqs';",
  "import { Producer } from 'kafkajs';",
  "import { sql } from 'drizzle-orm';",
  "import { PrismaClient } from '@prisma/client';",
  'declare const db2: Database;',
  'declare const sqs: SQSClient;',
  'declare const producer: Producer;',
  'declare const rows: unknown[];',
  'declare const prisma: PrismaClient;',
  'declare const bus: { all(items: unknown[]): void };',
  'declare function use(value: unknown): void;',
  'declare function require(name: string): any;',
  'declare const target: string;',
  'const db = knex({});',
  '',
].join('\n');

function run(body: string) {
  return typed(`${HEADER}export async function run() { ${body} }`);
}

function reports(body: string, ...found: readonly (readonly [string, string])[]) {
  return { ...run(body), errors: effects('', ...found).errors };
}

const QUERY = 'db("t").where({})';
const BUILT: readonly [string, string] = ['database', '`db().where()`'];
const INSERTED: readonly [string, string] = ['database', '`db().where()`'];

tester.runWithoutEngine('consumed builders', effectsProbe, {
  valid: [
    run(`use(${QUERY});`),
    run(`rows.unshift(${QUERY});`),
    run(`bus.all([${QUERY}]);`),
    run(`const later = [${QUERY}]; use(later);`),
  ],
  invalid: [
    reports(`return (${QUERY});`, BUILT),
    reports(`return ${QUERY} as object;`, INSERTED),
    reports(`const build = () => ${QUERY}; use(build);`, BUILT),
    reports(`rows.push(${QUERY});`, BUILT),
    reports(`await Promise.all([${QUERY}]);`, BUILT),
    reports(`await Promise.race([${QUERY}]);`, BUILT),
  ],
});

tester.runWithoutEngine('typed library calls', effectsProbe, {
  valid: [run('db2.close();'), run('await producer.connect();')],
  invalid: [
    reports('db2.prepare("x").run();', ['database', '`db2.prepare().run()`']),
    reports('await db2.backup(target);', ['database', '`db2.backup()`']),
    reports('await mysqlQuery("select 1");', ['database', '`mysqlQuery()`']),
    reports('await maybe();', ['database', '`maybe()`']),
    reports('await sqs.send(new ReceiveMessageCommand({}));', ['remote', '`sqs.send()`']),
    reports('const command = { a: 1 }; await sqs.send(command);', ['remote', '`sqs.send()`']),
    reports('await sqs.send(new ReceiveMessageCommand());', ['remote', '`sqs.send()`']),
    reports('await prisma.$executeRaw`delete from t`;', [
      'database,write',
      '`prisma.$executeRaw()`',
    ]),
    reports('const pg = require("pg"); await pg.query("select 1");', ['database', '`pg.query()`']),
  ],
});

const POOL = 'which calls `pool.query()`';

tester.runWithoutEngine('effects through helpers', effectsProbe, {
  valid: [
    run('await store.registered();'),
    run('await store.keyed([]);'),
    run('await store.declares();'),
    run('await store.five();'),
  ],
  invalid: [
    reports('await store.inPromise();', [
      'database',
      '`store.inPromise()`, which calls `pool.query()`',
    ]),
    reports('await store.invoked();', ['database', `\`store.invoked()\`, ${POOL}`]),
    reports('await store.mapped([]);', ['database', `\`store.mapped()\`, ${POOL}`]),
    reports('await store.four();', [
      'database',
      `\`store.four()\`, which calls \`three()\`, which calls \`two()\`, which calls \`one()\`, ${POOL}`,
    ]),
  ],
});

tester.run('no-retry-without-idempotency: unfollowed references', noUnsafeRetry, {
  valid: [
    'declare const task: () => Promise<void>; await pRetry(task);',
    'await pRetry(missing);',
  ].map((code) => typed(`import pRetry from 'p-retry';\n${code}\nexport {};`)),
  invalid: [],
});
