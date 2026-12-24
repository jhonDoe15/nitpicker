import { batchForm, GENERIC_FORM } from './advice/batch-forms.mts';
import { rule as ioInLoop } from './no-io-in-loop.mts';
import { typedIoProject } from '../../test-support/projects/typed-io-project.mts';

const STORE = [
  "import { Pool } from 'pg';",
  "import axios from 'axios';",
  "import { Model, type BelongsToGetAssociationMixin } from 'sequelize';",
  'export const pool = new Pool();',
  'export async function loadOrder(id: string) { return pool.query("select 1", [id]); }',
  'export async function loadPrice(id: string) { return axios.get(id); }',
  'export async function viaHelper(id: string) { return loadOrder(id); }',
  'export function format(id: string) { return id.trim(); }',
  'export async function saveBatch(rows: string[]) { return pool.query("insert", [rows]); }',
  'export class OrderService {',
  '  constructor(private readonly db: Pool) {}',
  '  async find(id: string) { return this.db.query("select 1", [id]); }',
  '}',
  'export class UserRepository { findById(id: string) { return id; } }',
  'export type OrderStore = { find(id: string): Promise<unknown> };',
  'export type Viewer = { update(id: string): void };',
  'export function createOrderStore(db: Pool): OrderStore {',
  '  return { find: (id) => db.query("select 1", [id]) };',
  '}',
  'export class Customer extends Model {',
  '  declare getAccount: BelongsToGetAssociationMixin<Customer>;',
  '}',
].join('\n');

const { tester, typed, typedScript } = typedIoProject('io-in-loop', STORE);

const STORE_IMPORT =
  "import { loadOrder, loadPrice, viaHelper, format, saveBatch, OrderService, UserRepository, createOrderStore, pool, Customer } from './store';\n";
const declared = 'declare const ids: string[];\ndeclare function use(value: unknown): void;\n';

function loop(statement: string, header = '') {
  return `${header}${STORE_IMPORT}${declared}export async function run() { for (const id of ids) { ${statement} } }`;
}

function body(statements: string) {
  return `${STORE_IMPORT}${declared}declare const parts: string[][];\nexport async function run() { ${statements} }`;
}

function caseOf(code: string, messageId: string, callee?: string) {
  const data = callee === undefined ? {} : { data: { callee, form: GENERIC_FORM } };
  return { ...typed(code), errors: [{ messageId, ...data }] };
}

const typeorm =
  "import { Repository } from 'typeorm';\ndeclare const repo: Repository<{ id: string }>;\n";
const prisma =
  "import { PrismaClient } from '@prisma/client';\nconst prisma = new PrismaClient();\n";
const kafka = "import { Producer } from 'kafkajs';\ndeclare const producer: Producer;\n";
const sqs =
  "import { SQSClient, SendMessageCommand, ReceiveMessageCommand } from '@aws-sdk/client-sqs';\n";
const dynamo = "import { DynamoDBClient, GetItemCommand } from '@aws-sdk/client-dynamodb';\n";
const knex = "import knex from 'knex';\nconst db = knex({});\n";
const viewer = "import type { Viewer } from './store';\ndeclare const viewer: Viewer;\n";

tester.run('no-io-in-loop with types', ioInLoop, {
  valid: [
    loop('format(id);'),
    body('declare const sql: string; for (const id of ids) { use(sql.replace(/;$/, id)); }'),
    body('declare const cache: Map<string, string>; for (const id of ids) { use(cache.get(id)); }'),
    body(
      'declare const connection: { send(data: string): void }; for (const id of ids) { connection.send(id); }',
    ),
    loop('new UserRepository().findById(id);'),
    loop('viewer.update(id);', viewer),
    loop('repo.create({ id });', typeorm),
    loop('entities.push(repo.create({ id }));', typeorm),
    loop('const made = repo.create({ id }); use(made);', typeorm),
    loop(
      'entities.push(repo.create({ id }));',
      "import { Repository } from 'typeorm';\ndeclare const repo: Repository<any>;\n",
    ),
    `${typeorm}${body('const entities = ids.map((id) => repo.create({ id })); void entities;')}`,
    loop("const qb = repo.createQueryBuilder('a'); builders.push(qb);", typeorm),
    loop("sub.push(repo.createQueryBuilder('a').where('a.id = :id', { id }));", typeorm),
    loop('await producer.send({ topic: "orders", messages: [id] });', kafka),
    loop('await new SQSClient().send(new SendMessageCommand({ QueueUrl: id }));', sqs),
    loop('new Customer().get(id);'),
    `${STORE_IMPORT}${declared}export async function run() { await Promise.all(ids.map((id) => loadPrice(id))); }`,
    loop('const store = createOrderStore(pool); use(store);'),
    body('for (const part of chunk(ids, 100)) { await saveBatch(part); }'),
    body('for (const part of parts) { await saveBatch(part); }'),
    body(
      'declare const option: { map(fn: (id: string) => unknown): unknown }; option.map((id) => loadOrder(id));',
    ),
    body('for (let i = 0; i < ids.length; i += 100) { await saveBatch(ids.slice(i, i + 100)); }'),
  ].map((code) => typed(code)),
  invalid: [
    caseOf(loop('await loadOrder(id);'), 'query', '`loadOrder()`, which calls `pool.query()`'),
    caseOf(
      loop('await viaHelper(id);'),
      'query',
      '`viaHelper()`, which calls `loadOrder()`, which calls `pool.query()`',
    ),
    caseOf(loop('await loadPrice(id);'), 'request', '`loadPrice()`, which calls `axios.get()`'),
    caseOf(loop('await axios(id);', "import * as axios from 'axios';\n"), 'request'),
    caseOf(loop('await new OrderService(pool).find(id);'), 'query'),
    caseOf(
      loop('const store = createOrderStore(pool); await store.find(id);'),
      'query',
      '`store.find()`, which calls `db.query()`',
    ),
    caseOf(loop('await new Customer().getAccount();'), 'query'),
    caseOf(loop('await new Customer().save();'), 'query'),
    {
      ...typed(loop('await repo.findOneBy({ id });', typeorm)),
      errors: [
        {
          messageId: 'query',
          data: { callee: '`repo.findOneBy()`', form: batchForm('repo.findOneBy()', 'typeorm') },
        },
      ],
    },
    {
      ...typed(loop('await repo.save(repo.create({ id }));', typeorm)),
      errors: [
        {
          messageId: 'query',
          data: { callee: '`repo.save()`', form: batchForm('repo.save()', 'typeorm') },
        },
      ],
    },
    caseOf(
      loop("await repo.createQueryBuilder('a').where('a.id = :id', { id }).getMany();", typeorm),
      'query',
    ),
    caseOf(loop('await prisma.user.findUnique({ where: { id } });', prisma), 'query'),
    caseOf(
      `${prisma}${declared}export async function run() { await Promise.all(ids.map((id) => prisma.user.findUnique({ where: { id } }))); }`,
      'concurrentQuery',
    ),
    caseOf(
      loop('await new DynamoDBClient().send(new GetItemCommand({ Key: id }));', dynamo),
      'query',
    ),
    caseOf(
      loop('await new SQSClient().send(new ReceiveMessageCommand({ QueueUrl: id }));', sqs),
      'request',
    ),
    {
      ...typed(loop('await db("users").where({ id });', knex)),
      errors: [
        {
          messageId: 'query',
          data: { callee: '`db().where()`', form: batchForm('db().where()', 'knex') },
        },
      ],
    },
    caseOf(loop('await fetch(id);'), 'request', '`fetch()`'),
    caseOf(
      loop(
        'entities.push(repo.create({ id }));',
        'declare const repo: { create(row: unknown): Promise<unknown> };\ndeclare const entities: unknown[];\n',
      ),
      'query',
    ),
    ...[
      'Array.from(ids, (id) => loadOrder(id));',
      'ids.sort((a, b) => { void loadOrder(a); return a.localeCompare(b); });',
      'for await (const id of ids) { await loadOrder(id); }',
      'new Map(ids.map((id) => [id, id])).forEach((value) => { void loadOrder(value); });',
      'for (const id of ids) { await saveBatch([id]); }',
    ].map((statements) => caseOf(body(statements), 'query')),
    {
      ...typedScript(
        "import { loadOrder } from './store';\nexport async function run(ids) { for (const id of ids) { await loadOrder(id); } }",
      ),
      errors: [{ messageId: 'query' }],
    },
  ],
});
