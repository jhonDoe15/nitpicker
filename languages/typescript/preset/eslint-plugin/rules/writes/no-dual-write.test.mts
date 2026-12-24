import { cases, typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { typedIoProject } from '../../test-support/projects/typed-io-project.mts';
import { rule } from './no-dual-write.mts';

const kafka = "import { send } from 'kafkajs';\n";

typescriptRuleTester().run('no-dual-write', rule, {
  valid: cases([
    `${kafka}export async function run(order) { await send({ topic: 'o', messages: [order] }); }`,
    'export async function run(order) { await orderRepository.save(order); await httpClient.post(order); }',
    `${kafka}export async function run(order) { await orderRepository.findById(order); await send(order); }`,
    `${kafka}export function routes(app) { app.post('/o', async (req) => { await orderRepository.save(req.body); }); app.post('/p', async (req) => { await send(req.body); }); }`,
    `${kafka}export function listen(bus) { bus.on('o', async (o) => { await orderRepository.save(o); }); bus.on('p', (o) => send(o)); }`,
    `${kafka}export async function run(order) { await redis.set(order.id, 1); await send(order); }`,
    `${kafka}export async function run(order) { while (order.open) { await send(order); } }`,
    `${kafka}export async function run(order) { const query = orderRepository.createQueryBuilder('o'); await send(query); }`,
  ]),
  invalid: [
    {
      code: `${kafka}app.post('/o', async (req) => { await orderRepository.save(req.body); await send(req.body); });`,
      errors: [{ messageId: 'dualWrite' }],
    },
    {
      code: `${kafka}await orderRepository.save(order);\nawait send(order);`,
      errors: [{ messageId: 'dualWrite' }],
    },
    {
      code: `${kafka}export async function run(order) { await orderRepository.save(order); await send(order); }`,
      errors: [
        {
          messageId: 'dualWrite',
          data: { message: '`send()`', write: '`orderRepository.save()`' },
        },
      ],
    },
  ],
});

const STORE = [
  "import { PrismaClient } from '@prisma/client';",
  "import { Producer } from 'kafkajs';",
  'export const prisma = new PrismaClient();',
  'export declare const producer: Producer;',
  'export async function saveOrder(id: string) { await prisma.order.create({ data: { id } }); }',
  "export async function publish(id: string) { await producer.send({ topic: 'o', messages: [id] }); }",
  'export async function saveAndPublish(id: string) { await saveOrder(id); await publish(id); }',
].join('\n');

const { tester, typed } = typedIoProject('dual-write', STORE);
const quiet = typedIoProject(
  'dual-write-without-broker',
  "import { Pool } from 'pg';\nexport const pool = new Pool();",
);

quiet.tester.run('no-dual-write in a project that imports no message broker', rule, {
  valid: [
    quiet.typed(
      "import { pool } from './store';\nexport async function run(producer: any) { await pool.query('insert into a values (1)'); await producer.send({ topic: 'a', messages: [] }); }",
    ),
  ],
  invalid: [],
});
const HEADER = [
  "import { Sequelize } from 'sequelize';",
  "import { prisma, producer, saveOrder, publish, saveAndPublish } from './store';",
  'declare const sequelize: Sequelize;',
  '',
].join('\n');

function run(body: string) {
  return typed(`${HEADER}export async function run(id: string) { ${body} }`);
}

const send = "await producer.send({ topic: 'o', messages: [id] });";
const relaySend = "await producer.send({ topic: 'o', messages: [row.id] });";
const mark = 'await prisma.order.update({ where: { id: row.id }, data: {} });';

tester.run('no-dual-write with types', rule, {
  valid: [
    typed('export async function run(id: string) { return id; }'),
    run('await saveAndPublish(id);'),
    run(`await prisma.order.findMany({ where: { id } }); ${send}`),
    run(
      'await prisma.$transaction(async (tx) => { await tx.order.create({ data: { id } }); await tx.user.create({ data: { id } }); });',
    ),
    run(`const later = async () => { ${send} }; await saveOrder(id); return later;`),
    run(
      "const rows = await prisma.order.findMany({ where: { id } }); for (const row of rows) { await producer.send({ topic: 'o', messages: [row.id] }); await prisma.order.update({ where: { id: row.id }, data: {} }); }",
    ),
    ...[
      `rows.forEach(async (row) => { ${relaySend} ${mark} });`,
      `for await (const row of rows) { ${relaySend} ${mark} }`,
      `for (const row of rows) { await publish(row.id); ${mark} }`,
      `let row; for (row of rows) { await publish(id); }`,
      `for (const row of rows) { await producer.send\`\${row.id}\`; ${mark} }`,
    ].map((body) => run(`const rows = await prisma.order.findMany({ where: { id } }); ${body}`)),
    run(
      `const row = await prisma.order.findUnique({ where: { id } }); if (!row) { return; } ${relaySend} ${mark}`,
    ),
    run(
      `const rows = await prisma.order.findMany({ where: { id } }); for (const row of rows) { await producer.send({ topic: 'o', messages: [row.id] }); await prisma.$executeRaw\`update orders set sent = true where id = \${row.id}\`; }`,
    ),
    run(
      `const rows = await prisma.order.findMany({ where: { id } }); await Promise.all(rows.map(async () => { ${send} }));`,
    ),
  ],
  invalid: [
    {
      ...run(
        `const rows = await prisma.order.findMany({ where: { id } }); rows.forEach(async () => { ${send} await prisma.order.update({ where: { id }, data: {} }); });`,
      ),
      errors: [{ messageId: 'dualWrite' }],
    },
    {
      ...run(`await prisma.order.create({ data: { id } }); ${send}`),
      errors: [
        {
          messageId: 'dualWrite',
          data: { message: '`producer.send()`', write: '`prisma.order.create()`' },
        },
      ],
    },
    {
      ...run('await saveOrder(id); await publish(id);'),
      errors: [
        {
          messageId: 'dualWrite',
          data: {
            message: '`publish()`, which calls `producer.send()`',
            write: '`saveOrder()`, which calls `prisma.order.create()`',
          },
        },
      ],
    },
    {
      ...run(
        `await prisma.$transaction(async (tx) => { await tx.order.create({ data: { id } }); ${send} });`,
      ),
      errors: [
        {
          messageId: 'insideTransaction',
          data: { message: '`producer.send()`', write: '`tx.order.create()`' },
        },
      ],
    },
    {
      ...run(
        `const t = await sequelize.transaction(); await saveOrder(id); t.afterCommit(async () => { ${send} }); await t.commit();`,
      ),
      errors: [{ messageId: 'afterCommit' }],
    },
    {
      ...run(
        `await prisma.$transaction(async (tx) => { await tx.order.create({ data: { id } }); }); ${send}`,
      ),
      errors: [{ messageId: 'afterCommit' }],
    },
    {
      ...run(
        `const rows = await prisma.order.findMany({ where: { id } }); for (const row of rows) { ${send} await prisma.order.update({ where: { id }, data: {} }); }`,
      ),
      errors: [{ messageId: 'dualWrite' }],
    },
    {
      ...run(
        `const rows = await prisma.order.findMany({ where: { id } }); for (const row of rows) { ${mark} ${relaySend} }`,
      ),
      errors: [{ messageId: 'dualWrite' }],
    },
    {
      ...typed(
        `${HEADER}export async function both(id: string) { await saveOrder(id); await publish(id); }\nexport async function caller(id: string) { await both(id); }`,
      ),
      errors: [{ messageId: 'dualWrite' }],
    },
  ],
});

const DELEGATE = [
  'export interface OrderDelegate {',
  '  create(args: { data: object }): runtime.PrismaPromise<{ id: string }>;',
  '}',
].join('\n');
const CLIENT = [
  'export interface PrismaClient {',
  '  $transaction<R>(work: (tx: Omit<PrismaClient, "$transaction">) => Promise<R>): Promise<R>;',
  '  get order(): OrderDelegate;',
  '  $executeRaw(text: TemplateStringsArray): Promise<number>;',
  '}',
].join('\n');
const RUNTIME = 'declare namespace runtime { interface PrismaPromise<T> extends Promise<T> {} }';
const NEW_CLIENT = 'export declare const PrismaClient: new () => PrismaClient;';
const GENERATED_FILES = {
  '../prisma/schema.prisma': [
    'generator source { provider = "prisma-client" output = "../generated/source" }',
    'generator output { provider = "prisma-client-js" output = "../generated/output" }',
  ].join('\n'),
  '../generated/source/client.ts': [
    "import type { OrderDelegate } from './models/Order';",
    `${CLIENT}\n${NEW_CLIENT}\nexport type Status = 'IN_REVIEW' | 'DONE';`,
  ].join('\n'),
  '../generated/source/models/Order.ts': `${RUNTIME}\n${DELEGATE}`,
  '../generated/output/index.d.ts': [
    "import $Public = runtime.Public;\nimport * as runtime from './library';",
    'export type PrismaPromise<T> = $Public.PrismaPromise<T>;',
    `${DELEGATE}\n${CLIENT}\n${NEW_CLIENT}\nexport type Status = 'IN_REVIEW' | 'DONE';`,
  ].join('\n'),
  '../generated/output/library.d.ts': [
    'export interface PrismaPromise<T> extends Promise<T> {}',
    'export declare namespace Public { interface PrismaPromise<T> extends Promise<T> {} }',
  ].join('\n'),
  'own-client.ts': `${RUNTIME}\n${DELEGATE}\n${CLIENT}\n${NEW_CLIENT}\nexport type Status = 'DONE';`,
};
const SOURCE_CLIENT = '../generated/source/client';
const OUTPUT_CLIENT = '../generated/output';
const jobs = typedIoProject('queue-jobs', 'export {};', GENERATED_FILES);

function withJobs(client: string, body: string) {
  return jobs.typed(
    [
      "import { Queue } from 'bullmq'; import type { Knex } from 'knex';",
      "import type { DataSource, Repository } from 'typeorm'; import { Model, type Sequelize } from 'sequelize';",
      `import { PrismaClient, type Status } from '${client}';`,
      "const store = new PrismaClient(); const audit = new PrismaClient(); const queue = new Queue('orders');",
      'declare const source: DataSource; declare const orderRepository: Repository<object>; declare const status: Status;',
      'declare const sequelize: Sequelize; declare const knex: Knex; class Order extends Model {} const row = new Order();',
      'async function saved() { return store.order.create({ data: {} }); }',
      'type Client = Pick<PrismaClient, "order">; async function savedWith(db: Client) { return db.order.create({ data: {} }); }',
      `export async function run() { ${body} }`,
    ].join('\n'),
  );
}

const add = "await queue.add('made', { orderId: order.id });";
const inTransaction = `await store.$transaction(async (tx) => { const order = await tx.order.create({ data: {} }); ${add} });`;
const throughHelper = `const order = await saved(); ${add}`;

const runner = 'const runner = source.createQueryRunner(); await runner.startTransaction();';
const runnerSave = "const order = await runner.manager.save({ id: '1' });";
const auditCreate = 'const order = await audit.order.create({ data: {} });';

function reported(messageId: 'dualWrite' | 'insideTransaction' | 'afterCommit', write: string) {
  return { errors: [{ messageId, data: { message: '`queue.add()`', write } }] };
}

jobs.tester.run('no-dual-write with jobs of a queue', rule, {
  valid: [
    withJobs('./own-client', inTransaction),
    withJobs('./own-client', throughHelper),
    ...[SOURCE_CLIENT, OUTPUT_CLIENT, '@prisma/client'].map((client) =>
      withJobs(client, "await queue.add(status.replace(/_./g, (part) => part[1] ?? ''), {});"),
    ),
  ],
  invalid: [
    ...[SOURCE_CLIENT, OUTPUT_CLIENT, '@prisma/client'].flatMap((client) => [
      {
        ...withJobs(client, inTransaction),
        ...reported('insideTransaction', '`tx.order.create()`'),
      },
      {
        ...withJobs(client, throughHelper),
        ...reported('dualWrite', '`saved()`, which calls `store.order.create()`'),
      },
    ]),
    ...(
      [
        [
          'insideTransaction',
          '`savedWith()`, which calls `db.order.create()`',
          `await store.$transaction(async (tx) => { const order = await savedWith(tx); ${add} });`,
        ],
        [
          'dualWrite',
          '`savedWith()`, which calls `db.order.create()`',
          `await store.$transaction(async (tx) => { const order = await savedWith(audit); ${add} });`,
        ],
        [
          'insideTransaction',
          '`tx.$executeRaw()`',
          `await store.$transaction(async (tx) => { const order = { id: '1' }; await tx.$executeRaw\`DELETE FROM orders\`; ${add} });`,
        ],
        [
          'dualWrite',
          '`[].order.create()`',
          `await store.$transaction(async (tx) => { const order = await [audit][0]!.order.create({ data: {} }); ${add} });`,
        ],
        [
          'afterCommit',
          '`tx.order.create()`',
          `const order = await store.$transaction(async (tx) => tx.order.create({ data: {} })); ${add}`,
        ],
        [
          'insideTransaction',
          '`tx.order.create()`',
          `await store.$transaction(async (tx) => { await orderRepository.save({}); const order = await tx.order.create({ data: {} }); ${add} });`,
        ],
        [
          'dualWrite',
          '`saved()`, which calls `store.order.create()`',
          `await store.$transaction(async (tx) => { const order = await saved(); ${add} });`,
        ],
        [
          'dualWrite',
          '`audit.order.create()`',
          `await store.$transaction(async (order) => { const made = await audit.order.create({ data: {} }); ${add} });`,
        ],
        [
          'dualWrite',
          '`audit.order.create()`',
          `await store.$transaction(async (tx) => { const order = await audit.order.create({ data: { tx: 1 } }); ${add} });`,
        ],
        [
          'afterCommit',
          '`tx.order.create()`',
          `await store.$transaction(async (tx) => { const order = await audit.$transaction(async (tx) => tx.order.create({ data: {} })); ${add} });`,
        ],
        [
          'insideTransaction',
          '`row.save()`',
          `await sequelize.transaction(async (t) => { const order = await row.save({ ...{}, transaction: t }); ${add} });`,
        ],
        [
          'insideTransaction',
          '`trx().insert()`',
          `await knex.transaction(async (trx) => { const order = await trx('orders').insert({}); ${add} });`,
        ],
        [
          'dualWrite',
          '`audit.order.create()`',
          `const t = await sequelize.transaction(); ${auditCreate} ${add} await t.commit();`,
        ],
        [
          'insideTransaction',
          '`runner.manager.save()`',
          `${runner} ${runnerSave} ${add} await runner.commitTransaction();`,
        ],
        [
          'dualWrite',
          '`runner.manager.save()`',
          `${runner} ${runnerSave} if (order) { await runner.commitTransaction(); } ${add}`,
        ],
      ] as const
    ).map(([messageId, write, body]) => ({
      ...withJobs(SOURCE_CLIENT, body),
      ...reported(messageId, write),
    })),
  ],
});

typescriptRuleTester().run('no-dual-write: relay loops over other sources', rule, {
  valid: cases([
    `${kafka}import { sql } from 'kysely'; export async function run() { const rows = await orderRepository.find(); for (const row of rows) { await send(row); await sql\`update o set sent = \${row.id}\`.execute(db); } }`,
  ]),
  invalid: [
    `${kafka}export async function run() { let rows; for (const row of rows) { await send(row); await orderRepository.save(row); } }`,
  ].map((code) => ({ code, errors: [{ messageId: 'dualWrite' }] })),
});
