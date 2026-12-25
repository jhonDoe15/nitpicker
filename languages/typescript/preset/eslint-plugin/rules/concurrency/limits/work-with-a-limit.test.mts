import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../unbounded-fan-out.mts';

const tester = typescriptRuleTester();
const unbounded = [{ messageId: 'unbounded' }];

tester.run('unbounded-fan-out on work that already has a limit', rule, {
  valid: [
    {
      name: 'parts from a helper with a longer name',
      code: [
        'const parts = chunkArray(urls, 20);',
        'for (const part of parts) {',
        '  await Promise.all(part.map((item) => fetch(item)));',
        '}',
      ].join('\n'),
    },
    {
      name: 'parts read by their index',
      code: [
        'const parts = splitIntoChunks(urls, 20);',
        'for (let index = 0; index < parts.length; index += 1) {',
        '  const part = parts[index];',
        '  await Promise.all(part.map((item) => fetch(item)));',
        '}',
      ].join('\n'),
    },
    {
      name: 'parts awaited one by one',
      code: [
        'const batches = toBatches(urls, this.batchSize);',
        'for await (const batch of batches) {',
        '  const requests = batch.map((item) => fetch(item));',
        '  await Promise.all(requests);',
        '}',
      ].join('\n'),
    },
    {
      name: 'a flush after every eight requests',
      code: [
        'let pending = [];',
        'for (const url of urls) {',
        '  pending.push(fetch(url));',
        '  if (pending.length === 8) {',
        '    await Promise.all(pending);',
        '    pending = [];',
        '  }',
        '}',
        'await Promise.all(pending);',
      ].join('\n'),
    },
    {
      name: 'a flush that empties the same list',
      code: [
        'const LIMIT = 8;',
        'const pending = [];',
        'for (const url of urls) {',
        '  pending.push(fetch(url));',
        '  if (pending.length >= LIMIT) {',
        '    await Promise.all(pending);',
        '    pending.length = 0;',
        '  }',
        '}',
        'await Promise.all(pending);',
      ].join('\n'),
    },
    {
      name: 'ten rows of a query',
      code: [
        'const orders = await prisma.order.findMany({ where: { open: true }, take: 10 });',
        'await Promise.all(orders.map((item) => fetch(item)));',
      ].join('\n'),
    },
    {
      name: 'fifty rows of a query builder',
      code: [
        'const orders = await repository.createQueryBuilder("o").where("o.open").take(50).getMany();',
        'await Promise.all(orders.map((item) => fetch(item)));',
      ].join('\n'),
    },
    {
      name: 'twenty rows of a select',
      code: [
        'const orders = await db.select().from(orderTable).limit(20);',
        'await Promise.all(orders.map((item) => fetch(item)));',
      ].join('\n'),
    },
    {
      name: 'the fields of one form',
      code: [
        'interface Form {',
        '  avatar: string;',
        '  banner: string;',
        '}',
        'export async function upload(form: Form) {',
        '  await Promise.all(Object.keys(form).map((field) => fetch(form[field])));',
        '}',
      ].join('\n'),
    },
    {
      name: 'a list from the configuration',
      code: [
        'const sources = config.getOptionalStringArray("sources") ?? [];',
        'await Promise.all(sources.map((item) => fetch(item)));',
      ].join('\n'),
    },
    {
      name: 'a list from the environment',
      code: [
        'const hosts = process.env.HOSTS.split(",");',
        'await Promise.all(hosts.map((item) => fetch(item)));',
      ].join('\n'),
    },
  ],
  invalid: [
    {
      name: 'groups that have no size',
      code: [
        'const groups = groupByCustomer(urls);',
        'for (const group of groups) {',
        '  await Promise.all(group.map((item) => fetch(item)));',
        '}',
      ].join('\n'),
      errors: unbounded,
    },
    {
      name: 'a part helper called without a size',
      code: [
        'for (const batch of toBatches(urls)) {',
        '  await Promise.all(batch.map((item) => fetch(item)));',
        '}',
      ].join('\n'),
      errors: unbounded,
    },
    {
      name: 'all parts at once',
      code: [
        'const parts = chunkArray(urls, 20);',
        'await Promise.all(parts.map((item) => fetch(item)));',
      ].join('\n'),
      errors: unbounded,
    },
    {
      name: 'a full list that is only logged',
      code: [
        'const pending = [];',
        'for (const url of urls) {',
        '  pending.push(fetch(url));',
        '  if (pending.length === 8) {',
        '    console.log("many requests");',
        '  }',
        '}',
        'await Promise.all(pending);',
      ].join('\n'),
      errors: unbounded,
    },
    {
      name: 'every row of a query',
      code: [
        'const orders = await prisma.order.findMany({ where: { open: true } });',
        'await Promise.all(orders.map((item) => fetch(item)));',
      ].join('\n'),
      errors: unbounded,
    },
    {
      name: 'as many rows as there are ids',
      code: [
        'const orders = await prisma.order.findMany({ take: ids.length });',
        'await Promise.all(orders.map((item) => fetch(item)));',
      ].join('\n'),
      errors: unbounded,
    },
    {
      name: 'the keys of a map from the caller',
      code: [
        'export async function upload(files: Record<string, string>) {',
        '  await Promise.all(Object.keys(files).map((name) => fetch(files[name])));',
        '}',
      ].join('\n'),
      errors: unbounded,
    },
  ],
});
