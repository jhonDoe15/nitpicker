import { LOOP_RULE, looped, naming } from './test-support/loop-effects.mts';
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
  return typed(`${HEADER}export async function run(ids: string[]) { ${looped(body)} }`);
}

function reports(body: string, ...found: readonly string[]) {
  return { ...run(body), errors: naming(...found) };
}

const QUERY = 'db("t").where({})';
const BUILT = '`db().where()`';

tester.runWithoutFixes(`${LOOP_RULE}: consumed builders`, {
  valid: [
    run(`use(${QUERY});`),
    run(`rows.unshift(${QUERY});`),
    run(`bus.all([${QUERY}]);`),
    run(`const later = [${QUERY}]; use(later);`),
  ],
  invalid: [
    reports(`rows.push(${QUERY});`, BUILT),
    reports(`await Promise.all([${QUERY}]);`, BUILT),
    reports(`await Promise.race([${QUERY}]);`, BUILT),
  ],
});

tester.runWithoutFixes(`${LOOP_RULE}: typed library calls`, {
  valid: [run('db2.close();'), run('await producer.connect();')],
  invalid: [
    reports('db2.prepare("x").run();', '`db2.prepare().run()`'),
    reports('await db2.backup(target);', '`db2.backup()`'),
    reports('await mysqlQuery("select 1");', '`mysqlQuery()`'),
    reports('await maybe();', '`maybe()`'),
    reports('await sqs.send(new ReceiveMessageCommand({}));', '`sqs.send()`'),
    reports('const command = { a: 1 }; await sqs.send(command);', '`sqs.send()`'),
    reports('await sqs.send(new ReceiveMessageCommand());', '`sqs.send()`'),
    reports('await prisma.$executeRaw`delete from t`;', '`prisma.$executeRaw()`'),
    reports('const pg = require("pg"); await pg.query("select 1");', '`pg.query()`'),
  ],
});

const POOL = 'which calls `pool.query()`';

tester.runWithoutFixes(`${LOOP_RULE}: effects through helpers`, {
  valid: [
    run('await store.registered();'),
    run('await store.keyed([]);'),
    run('await store.declares();'),
    run('await store.five();'),
  ],
  invalid: [
    reports('await store.inPromise();', '`store.inPromise()`, which calls `pool.query()`'),
    reports('await store.invoked();', `\`store.invoked()\`, ${POOL}`),
    reports('await store.mapped([]);', `\`store.mapped()\`, ${POOL}`),
    reports(
      'await store.four();',
      `\`store.four()\`, which calls \`three()\`, which calls \`two()\`, which calls \`one()\`, ${POOL}`,
    ),
  ],
});

tester.run('no-retry-without-idempotency: unfollowed references', {
  valid: [
    'declare const task: () => Promise<void>; await pRetry(task);',
    'await pRetry(missing);',
  ].map((code) => typed(`import pRetry from 'p-retry';\n${code}\nexport {};`)),
  invalid: [],
});
