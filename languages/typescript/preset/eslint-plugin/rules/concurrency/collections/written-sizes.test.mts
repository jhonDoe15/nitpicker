import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../unbounded-fan-out.mts';

function parts(size: string, declarations = ''): string {
  return [
    `export async function run(rows, input, size: ${declarations || 'number'}) {`,
    `  for (const part of toBatches(rows, ${size})) {`,
    '    await Promise.all(part.map((item) => fetch(item)));',
    '  }',
    '}',
  ].join('\n');
}

function page(limit: string): string {
  return [
    'export async function run(prisma, input) {',
    '  const total = await prisma.user.count();',
    `  const users = await prisma.user.findMany({ take: ${limit} });`,
    '  await Promise.all(users.map((user) => fetch(user.url)));',
    '}',
  ].join('\n');
}

function pushes(count: number): string {
  const lines = Array.from(
    { length: count },
    (_, index) => `    running.push(fetch(url + ${String(index)}));`,
  );
  return [
    'export async function run(urls) {',
    '  let running = [];',
    '  for (const url of urls) {',
    ...lines,
    '    if (running.length > 9) { await Promise.all(running); running = []; }',
    '  }',
    '  await Promise.all(running);',
    '}',
  ].join('\n');
}

function split(parameters: string, size: string): string {
  return `function toBatches(${parameters}) {}\n${parts(size)}`;
}

const SILENT = [
  split('rows: string[], most: number', 'input.most'),
  split('rows: string[], most = 20', 'input.most'),
  split('rows: string[]', 'input.most'),
  parts('size'),
  parts('size', 'number | undefined'),
  parts('input.batchSize'),
  parts('sizeOf(input)'),
  parts('{ size: 20 }'),
  parts('input.key, 20'),
  page('20'),
  page('input.limit'),
  page('input.sizes[0]()'),
  page('Math.min(await prisma.user.count(), 50)'),
  parts('size', 'Campaign'),
  split('rows: string[], most: any', 'input.most'),
  split('rows: string[], most: unknown', '20'),
  split('rows: string[], most: 10 | 20', '20'),
  split('rows: string[], most: string | number', '20'),
  split('rows: string[], options: Options', '{ size: 20 }'),
  `type Size = number;\n${split('rows: string[], most: Size', '20')}`,
  pushes(3),
  pushes(400),
];

const REPORTED = [
  split('rows: string[], campaign: string', 'input.campaign'),
  `declare function toBatches(rows: string[], campaign: string): string[][];\n${parts('input.campaign')}`,
  parts("'open'"),
  parts('`${input.state}`'),
  parts('true'),
  parts('{ state: input.state, ...input }'),
  parts('new Date()'),
  parts('size', 'string'),
  parts('size', "'open' | 'closed'"),
  `const state: string = readState();\n${parts('state')}`,
  split('rows: string[], tags: string[]', 'input.tags'),
  split('rows: string[], tags: readonly string[]', 'input.tags'),
  split('rows: string[], since: Date | null', 'input.since'),
  split('rows: string[], open?: boolean', 'input.open'),
  split('rows: string[], state: `is-${string}`', 'input.state'),
  page('total'),
  page('await prisma.user.countDocuments()'),
  page('input.limit ?? (await prisma.user.count())'),
];

const unbounded = [{ messageId: 'unbounded' as const }];

typescriptRuleTester().run('unbounded-fan-out and the sizes the code writes', rule, {
  valid: SILENT,
  invalid: REPORTED.map((code) => ({ code, errors: unbounded })),
});
