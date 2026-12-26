import { typedIoProject } from '../../test-support/projects/typed-io-project.mts';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-lazy-relation-in-loop.mts';

const ENTITIES = [
  "import { Entity, Column, ManyToOne, OneToMany } from 'typeorm';",
  '@Entity()',
  'export class Customer {',
  '  @Column() name = "";',
  '}',
  '@Entity()',
  'export class Order {',
  '  @Column() total = 0;',
  '  @ManyToOne(() => Customer, { lazy: true }) customer!: Promise<Customer>;',
  '  @ManyToOne(() => Customer) buyer!: Customer;',
  '  @OneToMany(() => Customer, (customer: Customer) => customer) lines!: Promise<Customer[]>;',
  '}',
].join('\n');

const SCHEMAS = [
  "import { EntitySchema, Repository } from 'typeorm';",
  'export interface Invoice { id: number; payer: Promise<object>; owner: Promise<object> }',
  'export const InvoiceSchema = new EntitySchema<Invoice>({',
  "  name: 'Invoice',",
  "  relations: { payer: { type: 'many-to-one', lazy: true }, owner: { type: 'many-to-one' } },",
  '});',
  'export declare const shipments: Repository<any>;',
].join('\n');

const PARCELS = [
  "import * as typeorm from 'typeorm';",
  "import { ManyToOne as Mine } from './own';",
  "const NAME = 'Computed';",
  'export interface Parcel { courier: Promise<object> }',
  "export const ParcelSchema = new typeorm.EntitySchema({ name: 'Parcel', relations: { courier: { lazy: true } } });",
  'export const Unnamed = new typeorm.EntitySchema<Parcel>({ name: NAME });',
  'export const Bare = new typeorm.EntitySchema({ relations: { depot: { lazy: true } } });',
  'export const Empty = new typeorm.EntitySchema;',
  'export const index = new Map();',
  'export default class {',
  '  @typeorm.Column() plain = 0;',
  '}',
].join('\n');

const ANONYMOUS = [
  "import { ManyToOne } from 'typeorm';",
  "import { ManyToOne as Own } from './own';",
  'export default class {',
  '  note = "";',
  '  @ManyToOne(() => Object, { lazy: true }) parent!: Promise<object>;',
  '  @Own(() => Object, { lazy: true }) sibling!: Promise<object>;',
  '}',
].join('\n');

const SCRIPT_SCHEMA = [
  "const { EntitySchema } = require('typeorm');",
  "module.exports = new EntitySchema({ name: 'Shipment', relations: { carrier: { lazy: true } } });",
].join('\n');

const { tester, typed, typedScript } = typedIoProject('lazy-relation', ENTITIES, {
  'schemas.ts': SCHEMAS,
  'shipment.cjs': SCRIPT_SCHEMA,
  'own.ts': 'export declare function ManyToOne(type: object, options: object): PropertyDecorator;',
  'parcels.ts': PARCELS,
  'anonymous.ts': ANONYMOUS,
});

const HEADER = [
  "import { Repository, EntityManager } from 'typeorm';",
  "import { Order } from './store';",
  "import type { Invoice } from './schemas';",
  'declare const orders: Repository<Order>;',
  'declare const invoices: Repository<Invoice>;',
  'declare const manager: EntityManager;',
  'declare function use(value: unknown): void;',
  'declare const loaded: Order[];',
  'declare const base: object;',
  "import Node from './anonymous';",
  "import type { Parcel } from './parcels';",
  'declare const nodes: Repository<Node>;',
  'declare const parcels: Repository<Parcel>;',
  'declare const untyped: Repository<any>;',
  'declare const other: Repository<{ payer: Promise<object> }[]>;',
  'declare const custom: { find(): Promise<Order[]> };',
  'declare const relationNames: string[];',
  'declare const mapperFn: (order: Order) => void;',
  '',
].join('\n');

const HELPERS = [
  'async function toDto(order: Order) { return { order, customer: await order.customer }; }',
  'function plain(order: Order) { return order.total; }',
  'class Mapper { async toDto(order: Order) { return await order.customer; } }',
  'const mapper = new Mapper();',
  '',
].join('\n');

function inRun(body: string) {
  return `${HEADER}export async function run() { ${body} }`;
}

function withHelpers(body: string) {
  return typed(`${HEADER}${HELPERS}export async function run() { ${body} }`);
}

function suggestion(output: string | undefined, helpers = false) {
  const code = helpers
    ? `${HEADER}${HELPERS}export async function run() { ${output ?? ''} }`
    : inRun(output ?? '');
  return output === undefined ? {} : { suggestions: [{ messageId: 'addRelation', output: code }] };
}

function helperError(helper: string, output?: string) {
  const data = { access: 'order.customer', entity: 'Order', relation: 'customer' };
  return {
    messageId: 'lazyHelper',
    data: { helper, origin: 'orders.find()', ...data },
    ...suggestion(output, true),
  };
}

function invalid(body: string, output?: string, data?: Record<string, string>) {
  return {
    ...typed(inRun(body)),
    errors: [{ messageId: 'lazy', ...(data ? { data } : {}), ...suggestion(output) }],
  };
}

const loop = 'for (const order of found) { use(await order.customer); }';

tester.run('no-lazy-relation-in-loop', rule, {
  valid: [
    ...[
      `const found = await orders.find({ relations: ['customer'] }); ${loop}`,
      `const found = await orders.find({ relations: { customer: true } }); ${loop}`,
      `const found = await orders.find({ relations: ['customer.address'] }); ${loop}`,
      `const found = await orders.find(base); ${loop}`,
      `const found = await orders.find({ ...base }); ${loop}`,
      `const found = await orders.createQueryBuilder('o').leftJoinAndSelect('o.customer', 'c').getMany(); ${loop}`,
      `const found = loaded; ${loop}`,
      'for (const order of loaded) { use(await order.customer); }',
      'const found = await orders.find(); for (const order of found) { use(order.buyer); }',
      'const found = await orders.find(); for (const order of found) { use(order.total); }',
      'const found = await orders.find(); const first = found[0]; use(await first.customer);',
      'const found = await orders.find(); for (const order of found) { const other = found[0]; use(await other.customer); }',
      `const found = await manager.find(Order, { relations: ['customer'] }); ${loop}`,
      'for (const invoice of await invoices.find()) { use(await invoice.owner); }',
      'const found = await orders.find(); for (const order of found) { if (order.total) { return await order.customer; } }',
      'const found = await orders.find(); for (const order of found) { if (order.total) { const { customer } = order; use(await customer); break; } }',
      'const found = await orders.find(); for (const order of found) { const { buyer } = order; use(await buyer); }',
      "const found = await orders.find({ relations: ['customer'] }); for (const order of found) { const { customer } = order; use(await customer); }",
      'const found = await orders.find(); for (const order of found) { const { ...rest } = order; use(rest); }',
      'const found = await orders.find(); for (const { customer } of found) { use(await customer); }',
      'const found = await orders.find(); for (const order of found) { const { customer = null } = order; use(await customer); }',
      'const found = await orders.find(); for (const order of found) { const { [key]: value } = order; use(await value); }',
      `const found = await orders.find({ relations: relationNames }); ${loop}`,
      `const found = await orders.find({ relations: [,] }); ${loop}`,
      `const found = await orders['find'](); ${loop}`,
      `const found = await orders.query(); ${loop}`,
      `const found = await custom.find(); ${loop}`,
      'declare const local: Order[]; for (const order of local) { use(await order.customer); }',
      'const current = loaded[0]; let cursor; for (cursor of await orders.find()) { use(await current.customer); }',
      'const current = loaded[0]; while (busy()) { use(await current.customer); }',
      'for (const node of await nodes.find()) { use(await node.sibling); }',
      'for (const list of await other.find()) { use(await list.payer); }',
      'class Box { #item; async load() { for (const box of await orders.find()) { use(await box.#item); } } }',
    ].map((body) => typed(inRun(body))),
    ...[
      'const found = await orders.find(); for (const order of found) { use(plain(order)); }',
      "const found = await orders.find({ relations: ['customer'] }); use(found.map(toDto));",
      'const found = await orders.find(); use(toDto(found[0]));',
      'for (const order of loaded) { use(toDto(order)); }',
      'use(loaded.map(toDto));',
      'async function total({ total }: Order) { return total; } const found = await orders.find(); use(found.map(total));',
      'const found = await orders.find(); use(found.map(mapperFn));',
      'const found = await orders.find(); use(found.map(missing.dto));',
    ].map(withHelpers),
  ],
  invalid: [
    {
      ...withHelpers(
        'const found = await orders.find(); for (const order of found) { use(await toDto(order)); }',
      ),
      errors: [
        helperError(
          'toDto',
          "const found = await orders.find({ relations: ['customer'] }); for (const order of found) { use(await toDto(order)); }",
        ),
      ],
    },
    {
      ...withHelpers(
        'const found = await orders.find(); use(await Promise.all(found.map(toDto)));',
      ),
      errors: [
        helperError(
          'toDto',
          "const found = await orders.find({ relations: ['customer'] }); use(await Promise.all(found.map(toDto)));",
        ),
      ],
    },
    {
      ...withHelpers('const found = await orders.find(); use(found.map(mapper.toDto));'),
      errors: [
        helperError(
          'mapper.toDto',
          "const found = await orders.find({ relations: ['customer'] }); use(found.map(mapper.toDto));",
        ),
      ],
    },
    {
      ...withHelpers(
        'for (const order of await orders.find()) { use(await mapper.toDto(order)); }',
      ),
      errors: [
        helperError(
          'mapper.toDto',
          "for (const order of await orders.find({ relations: ['customer'] })) { use(await mapper.toDto(order)); }",
        ),
      ],
    },
    invalid(
      `const found = await orders.find(); ${loop}`,
      `const found = await orders.find({ relations: ['customer'] }); ${loop}`,
      { entity: 'Order', relation: 'customer', origin: 'orders.find()' },
    ),
    invalid(
      `const found = await orders.find({ where: { total: 1 } }); ${loop}`,
      `const found = await orders.find({ where: { total: 1 }, relations: ['customer'] }); ${loop}`,
    ),
    invalid(
      'const found = await orders.find(); for (const order of found) { use(order.customer.then((c) => c.name)); }',
      "const found = await orders.find({ relations: ['customer'] }); for (const order of found) { use(order.customer.then((c) => c.name)); }",
    ),
    invalid(
      'const found = await orders.find(); for (const order of found) { const { customer } = order; use(await customer); }',
      "const found = await orders.find({ relations: ['customer'] }); for (const order of found) { const { customer } = order; use(await customer); }",
    ),
    invalid(
      `const found = await orders.find({ relations: ['lines'] }); ${loop}`,
      `const found = await orders.find({ relations: ['lines', 'customer'] }); ${loop}`,
    ),
    invalid(
      'const found = await orders.find(); for (const order of found) { const { customer: owner } = order; use(await owner); }',
      "const found = await orders.find({ relations: ['customer'] }); for (const order of found) { const { customer: owner } = order; use(await owner); }",
    ),
    invalid(`const found = await orders.findBy({ total: 1 }); ${loop}`),
    invalid(
      `const found = await orders.createQueryBuilder('o')['where']('o.total > 0').getMany(); ${loop}`,
    ),
    invalid(
      'for (const node of await nodes.find()) { use(await node.parent); }',
      "for (const node of await nodes.find({ relations: ['parent'] })) { use(await node.parent); }",
      { entity: 'entity', relation: 'parent', origin: 'nodes.find()' },
    ),
    invalid(
      'for (const parcel of await parcels.find()) { use(await parcel.courier); }',
      undefined,
      {
        entity: 'Parcel',
        relation: 'courier',
        origin: 'parcels.find()',
      },
    ),
    invalid('for (const row of await untyped.find()) { use(await row.payer); }', undefined, {
      entity: 'Invoice',
      relation: 'payer',
      origin: 'untyped.find()',
    }),
    invalid('for (const row of await untyped.find()) { use(await row.depot); }', undefined, {
      entity: 'entity',
      relation: 'depot',
      origin: 'untyped.find()',
    }),
    invalid(
      `const found = await orders.createQueryBuilder('o').where('o.total > 0').getMany(); ${loop}`,
    ),
    invalid(
      'for (const order of await orders.find()) { use(await order.customer); }',
      "for (const order of await orders.find({ relations: ['customer'] })) { use(await order.customer); }",
    ),
    invalid(
      'const found = await orders.find(); await Promise.all(found.map(async (order) => use(await order.lines)));',
      "const found = await orders.find({ relations: ['lines'] }); await Promise.all(found.map(async (order) => use(await order.lines)));",
    ),
    invalid(
      `const found = await manager.find(Order); ${loop}`,
      `const found = await manager.find(Order, { relations: ['customer'] }); ${loop}`,
      { entity: 'Order', relation: 'customer', origin: 'manager.find()' },
    ),
    invalid(
      'for (const invoice of await invoices.find()) { use(await invoice.payer); }',
      undefined,
      { entity: 'Invoice', relation: 'payer', origin: 'invoices.find()' },
    ),
    {
      ...typedScript(
        "import { shipments } from './schemas';\nexport async function run() { for (const shipment of await shipments.find()) { await shipment.carrier; } }",
      ),
      errors: [
        {
          messageId: 'lazy',
          data: { entity: 'Shipment', relation: 'carrier', origin: 'shipments.find()' },
        },
      ],
    },
  ],
});

typescriptRuleTester().run('no-lazy-relation-in-loop without types', rule, {
  valid: [{ code: inRun(`const found = await orders.find(); ${loop}`) }],
  invalid: [],
});

tester.run('no-lazy-relation-in-loop: rows the rule does not trace', rule, {
  valid: [
    typed(
      inRun(
        'var rows = await orders.find(); var rows = loaded; for (const order of rows) { await order.customer; }',
      ),
    ),
    typed(
      inRun(
        'let rows = await orders.find(); rows = loaded; for (const order of rows) { await order.customer; }',
      ),
    ),
    typed(
      inRun(
        'let order: Order; for (order of await orders.find()) { order = loaded[0]; await order.customer; }',
      ),
    ),
    typed(inRun('let order = loaded[0]; for (order of loaded) { await order.customer; }')),
    typed(
      `${HEADER}export async function run(rows: Order[]) { for (const order of rows) { await order.customer; } }`,
    ),
    typed(
      inRun('for (const order of await orders.query("x")) { await (order as Order).customer; }'),
    ),
    typed(
      `declare const feed: { list(): Promise<Order[]> };\n${inRun('for (const order of await feed.list()) { await order.customer; }')}`,
    ),
    typed(
      `${HEADER}async function another(order: Order) { return await loaded[0]!.customer; }\nexport async function run() { for (const order of await orders.find()) { use(await another(order)); } }`,
    ),
    typed(
      `${HEADER}async function plain(order: Order) { return await base; }\nexport async function run() { for (const order of await orders.find()) { use(await plain(order)); } }`,
    ),
  ],
  invalid: [
    invalid(
      'let order: Order; for (order of await orders.find()) { await order.customer; }',
      "let order: Order; for (order of await orders.find({ relations: ['customer'] })) { await order.customer; }",
    ),
    invalid(
      'let rows = await orders.find(); for (const order of rows) { await order.customer; }',
      "let rows = await orders.find({ relations: ['customer'] }); for (const order of rows) { await order.customer; }",
    ),
    invalid(
      'for (const order of await orders.find()) { await (order as Order).customer; }',
      "for (const order of await orders.find({ relations: ['customer'] })) { await (order as Order).customer; }",
    ),
    invalid(
      'for (const order of await orders.find()) { const { customer } = order!; await customer; }',
      "for (const order of await orders.find({ relations: ['customer'] })) { const { customer } = order!; await customer; }",
    ),
  ],
});
