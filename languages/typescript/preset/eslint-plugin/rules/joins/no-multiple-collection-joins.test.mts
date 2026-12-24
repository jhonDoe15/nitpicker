import { rmSync } from 'node:fs';
import { afterAll } from 'vitest';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-multiple-collection-joins.mts';
import {
  caseIn,
  crossed,
  type JoinCase,
  type JoinCaseWithErrors,
  type JoinError,
} from './test-support/join-cases.mts';
import { ormProject } from './test-support/orm-stubs.mts';

const MANIFEST = JSON.stringify({ dependencies: { '@mikro-orm/core': '^6.0.0' } });
const root = ormProject();
const selectInConfig = ormProject({
  'package.json': MANIFEST,
  'mikro-orm.config.ts': "export default { loadStrategy: 'select-in' };",
});
const CORE = 'node_modules/@mikro-orm/core/package.json';
const version5 = ormProject({
  'package.json': MANIFEST,
  [CORE]: JSON.stringify({ version: '5.9.8' }),
});
const version7 = ormProject({
  'package.json': MANIFEST,
  [CORE]: JSON.stringify({ version: '7.2.16' }),
});
const mongo = ormProject({
  'package.json': JSON.stringify({ dependencies: { '@mikro-orm/mongodb': '^6.0.0' } }),
  'mikro-orm.config.ts': 'export default { loadStrategy: LoadStrategy.JOINED };',
});
const noVersion = ormProject({ 'package.json': MANIFEST, [CORE]: '{}' });
const joinedConfig = ormProject({
  'package.json': MANIFEST,
  [CORE]: JSON.stringify({ version: '7.2.16' }),
  'mikro-orm.config.ts': 'export default { loadStrategy: LoadStrategy.JOINED };',
});
afterAll(() => {
  const versions = [version5, version7, noVersion];
  for (const projectRoot of [root, selectInConfig, joinedConfig, mongo, ...versions]) {
    rmSync(projectRoot, { recursive: true, force: true });
  }
});

const tester = typescriptRuleTester({ project: './tsconfig.json', tsconfigRootDir: root });

const TYPEORM = [
  "import { EntityManager, Repository } from 'typeorm';",
  "import { Customer, Item, Order } from './entities';",
  'declare const orders: Repository<Order>;',
  'declare const items: Repository<Item>;',
  'declare const manager: EntityManager;',
].join('\n');
const MIKRO = [
  "import { EntityManager, EntityRepository, LoadStrategy } from '@mikro-orm/core';",
  "import { Author } from './entities';",
  'declare const em: EntityManager;',
  'declare const authors: EntityRepository<Author>;',
  'declare function pick(): LoadStrategy;',
].join('\n');
const SEQUELIZE = "import { Invoice, Line } from './entities';";

function typed(header: string, body: string): JoinCase;
function typed(header: string, body: string, errors: JoinError[]): JoinCaseWithErrors;
function typed(header: string, body: string, errors?: JoinError[]): JoinCase | JoinCaseWithErrors {
  return errors === undefined
    ? caseIn(root, { header, body })
    : caseIn(root, { header, body, errors });
}

function suggested(
  header: string,
  output: string,
  errors: JoinError[],
  messageId: string,
): JoinError[] {
  const text = `${header}\nexport async function run() {\n${output}\n}\n`;
  return errors.map((error) => ({ ...error, suggestions: [{ messageId, output: text }] }));
}

tester.run('no-multiple-collection-joins', rule, {
  valid: [
    typed(
      TYPEORM,
      [
        "const qb = orders.createQueryBuilder('o');",
        "const withItems = await qb.clone().leftJoinAndSelect('o.items', 'i').getMany();",
        "const withPayments = await qb.clone().leftJoinAndSelect('o.payments', 'p').getMany();",
        'return [withItems, withPayments];',
      ].join('\n'),
    ),
    typed(
      TYPEORM,
      [
        'const flag = Math.random() > 0.5;',
        "const qb = orders.createQueryBuilder('o');",
        "if (flag) { qb.leftJoinAndSelect('o.items', 'i'); } else { qb.leftJoinAndSelect('o.payments', 'p'); }",
        'return qb.getMany();',
      ].join('\n'),
    ),
    typed(TYPEORM, "return orders.find({ relations: ['items', 'customer'] });"),
    typed(TYPEORM, "return orders.find({ relations: ['items', 'items.options'] });"),
    typed(
      TYPEORM,
      'return orders.find({ relations: { items: { options: true }, customer: true } });',
    ),
    typed(
      TYPEORM,
      "return orders.find({ relations: ['items', 'payments'], relationLoadStrategy: 'query' });",
    ),
    typed(TYPEORM, 'return orders.find({ relations: { items: true, payments: false } });'),
    typed(TYPEORM, "return orders.find({ relations: ['items', 'missing', 'missing.payments'] });"),
    typed(
      TYPEORM,
      "return Promise.all([orders.find({ relations: ['items'] }), orders.find({ relations: ['payments'] })]);",
    ),
    typed(
      TYPEORM,
      "const local = { find: (o: object) => o }; return local.find({ relations: ['items', 'payments'] });",
    ),
    typed(
      TYPEORM,
      "return orders.createQueryBuilder('o').leftJoinAndSelect('o.items', 'i').leftJoinAndSelect('o.customer', 'c').leftJoinAndSelect('i.options', 'op').getMany();",
    ),
    typed(
      TYPEORM,
      "return orders.createQueryBuilder('o').leftJoinAndSelect(Item, 'i', 'i.orderId = o.id').leftJoinAndSelect('o.items', 'x').getMany();",
    ),
    typed(
      MIKRO,
      "return em.find(Author, {}, { populate: ['books', 'prizes'], strategy: 'select-in' });",
    ),
    typed(
      MIKRO,
      "return em.find(Author, {}, { populate: ['books', 'mentor'], strategy: LoadStrategy.JOINED });",
    ),
    typed(
      MIKRO,
      "return em.find(Author, {}, { populate: ['books', 'prizes'], strategy: pick() });",
    ),
    typed(
      SEQUELIZE,
      "return Invoice.findAll({ include: [{ model: Line, as: 'lines' }, { association: 'buyer' }] });",
    ),
    typed(
      SEQUELIZE,
      "return Invoice.findAll({ include: [{ association: 'lines', separate: true }, 'refunds'] });",
    ),
    typed(SEQUELIZE, 'return Invoice.findAll({ include: [Line] });'),
    typed(SEQUELIZE, 'return Invoice.findAll({ include: [{ all: true }] });'),
  ],
  invalid: [
    typed(
      TYPEORM,
      "return orders.find({ relations: ['items', 'payments'] });",
      crossed('typeorm', 'items', 'payments'),
    ),
    typed(
      TYPEORM,
      'return orders.findOne({ relations: { items: true, payments: true } });',
      suggested(
        TYPEORM,
        "return orders.findOne({ relations: { items: true, payments: true }, relationLoadStrategy: 'query' });",
        crossed('typeorm', 'items', 'payments'),
        'queryStrategy',
      ),
    ),
    typed(
      TYPEORM,
      "const relations = ['items', 'customer.addresses'];\nreturn orders.findAndCount({ where: {}, relations });",
      crossed('typeorm', 'items', 'customer.addresses'),
    ),
    typed(
      TYPEORM,
      "return items.find({ relations: ['options.tags', 'options.notes'] });",
      crossed('typeorm', 'options.tags', 'options.notes'),
    ),
    typed(
      TYPEORM,
      'return items.find({ relations: { options: { tags: true }, labels: true } });',
      crossed('typeorm', 'options', 'labels'),
    ),
    typed(
      TYPEORM,
      "return manager.find(Order, { relations: ['items', 'payments'] });",
      crossed('typeorm', 'items', 'payments'),
    ),
    typed(
      TYPEORM,
      "return orders.createQueryBuilder('o').leftJoinAndSelect('o.items', 'i').innerJoinAndSelect('o.payments', 'p').getMany();",
      crossed('typeorm', 'items', 'payments'),
    ),
    typed(
      TYPEORM,
      "return manager.createQueryBuilder(Item, 'i').leftJoinAndSelect('i.options', 'op').leftJoinAndSelect('op.tags', 't').leftJoinAndSelect('op.notes', 'n').getMany();",
      crossed('typeorm', 'options.tags', 'options.notes'),
    ),
    typed(
      TYPEORM,
      "return manager.createQueryBuilder().select('o').from(Order, 'o').leftJoinAndSelect('o.items', 'i').leftJoinAndSelect('o.payments', 'p').getMany();",
      crossed('typeorm', 'items', 'payments'),
    ),
    typed(
      TYPEORM,
      "const query = orders.createQueryBuilder('o').leftJoinAndSelect('o.items', 'i');\nquery.leftJoinAndSelect('o.payments', 'p');\nreturn query.getMany();",
      crossed('typeorm', 'items', 'payments'),
    ),
    typed(
      MIKRO,
      "return em.find(Author, {}, { populate: ['books', 'prizes'] });",
      suggested(
        MIKRO,
        "return em.find(Author, {}, { populate: ['books', 'prizes'], strategy: 'select-in' });",
        crossed('mikroOrm', 'books', 'prizes'),
        'selectIn',
      ),
    ),
    typed(
      MIKRO,
      "return em.find(Author, {}, { populate: ['books', 'prizes'], strategy: undefined });",
      crossed('mikroOrm', 'books', 'prizes'),
    ),
    typed(
      MIKRO,
      "return em.find(Author, {}, { populate: ['books', 'prizes'], strategy: 'joined' });",
      crossed('mikroOrm', 'books', 'prizes'),
    ),
    typed(
      MIKRO,
      "return authors.findAll({ populate: ['books', 'prizes'], strategy: LoadStrategy.JOINED });",
      crossed('mikroOrm', 'books', 'prizes'),
    ),
    typed(
      SEQUELIZE,
      "return Invoice.findAll({ include: [{ model: Line, as: 'lines' }, { association: 'refunds' }] });",
      crossed('sequelize', 'lines', 'refunds'),
    ),
    typed(
      SEQUELIZE,
      "return Invoice.findByPk(1, { include: ['lines', { association: 'refunds', required: false }] });",
      crossed('sequelize', 'lines', 'refunds'),
    ),
    typed(
      SEQUELIZE,
      "return Invoice.findAndCountAll({ include: [{ association: 'lines', separate: false }, 'refunds'] });",
      crossed('sequelize', 'lines', 'refunds'),
    ),
  ],
});

for (const [name, projectRoot] of [
  ['a project whose MikroORM config selects in by default', selectInConfig],
  ['a project on MikroORM 5, which selects in by default', version5],
  ['a project on MikroORM 7, which balances by default', version7],
  ['a project whose MikroORM version cannot be read', noVersion],
] satisfies [string, string][]) {
  typescriptRuleTester({ project: './tsconfig.json', tsconfigRootDir: projectRoot }).run(
    name,
    rule,
    {
      valid: [
        caseIn(projectRoot, {
          header: MIKRO,
          body: "return em.find(Author, {}, { populate: ['books', 'prizes'] });",
        }),
      ],
      invalid: [
        caseIn(projectRoot, {
          header: MIKRO,
          body: "return em.find(Author, {}, { populate: ['books', 'prizes'], strategy: 'joined' });",
          errors: crossed('mikroOrm', 'books', 'prizes'),
        }),
      ],
    },
  );
}

typescriptRuleTester({ project: './tsconfig.json', tsconfigRootDir: joinedConfig }).run(
  'a MikroORM 7 project whose config joins by default',
  rule,
  {
    valid: [
      caseIn(joinedConfig, {
        header: MIKRO,
        body: "return em.find(Author, {}, { populate: ['books', 'prizes'], strategy: 'select-in' });",
      }),
    ],
    invalid: [
      caseIn(joinedConfig, {
        header: MIKRO,
        body: "return em.find(Author, {}, { populate: ['books', 'prizes'] });",
        errors: suggested(
          MIKRO,
          "return em.find(Author, {}, { populate: ['books', 'prizes'], strategy: 'select-in' });",
          crossed('mikroOrm', 'books', 'prizes'),
          'selectIn',
        ),
      }),
    ],
  },
);

typescriptRuleTester({ project: './tsconfig.json', tsconfigRootDir: mongo }).run(
  'a MikroORM 6 project on MongoDB, which never joins',
  rule,
  {
    valid: [
      "return em.find(Author, {}, { populate: ['books', 'prizes'] });",
      "return em.find(Author, {}, { populate: ['books', 'prizes'], strategy: 'joined' });",
    ].map((body) => caseIn(mongo, { header: MIKRO, body })),
    invalid: [],
  },
);

typescriptRuleTester().run('no-multiple-collection-joins without types', rule, {
  valid: ["em.find(Author, {}, { populate: ['books', 'prizes'], strategy: 'joined' });"],
  invalid: [],
});
