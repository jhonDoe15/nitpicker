import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../unbounded-fan-out.mts';

const unbounded = { messageId: 'unbounded' };

function sent(collection: string): string {
  return `await Promise.all(${collection}.map((item) => fetch(item)));`;
}

function inLoop(loop: string, collection: string): string {
  return `${loop} {\n  ${sent(collection)}\n}`;
}

function flushed(condition: string, branch: string): string {
  return [
    'let pending = [];',
    'const most = urls.length;',
    'for (const url of urls) {',
    '  pending.push(fetch(url));',
    `  if (${condition}) {`,
    `    ${branch}`,
    '  }',
    '}',
    'await Promise.all(pending);',
  ].join('\n');
}

function uploads(type: string, declarations = ''): string {
  return [
    declarations,
    `export async function upload(form: ${type}) {`,
    `  ${sent('Object.values(form)')}`,
    '}',
  ].join('\n');
}

const FLUSH = 'await Promise.all(pending); pending = [];';

function capped(most: string): string {
  return [
    'const running = [];',
    `for (let i = 0; i < ${most}; i += 1) {`,
    '  running.push(fetch(urls[i]));',
    '}',
    'await Promise.all(running);',
  ].join('\n');
}

const SILENT = [
  inLoop('for (const [index, part] of toChunks(urls, 20).entries())', 'part'),
  inLoop('for (const part of urls.chunk(20))', 'part'),
  inLoop('for (const part of splitEvery(20, urls))', 'part'),
  inLoop('for (let i = 0; i < n; i += 1)', 'makeBatches(urls, size)[i]'),
  `const parts = makeBatches(urls, size);\n${inLoop('while (parts.length > 0)', 'parts.shift()')}`,
  capped('Math.min(LIMIT, urls.length)'),
  capped('Math.min(urls.length, 8)'),
  `const count = Math.min(urls.length, 8);\n${capped('count')}`,
  'await Promise.all(Array.from({ length: Math.min(8, urls.length) }, () => fetch(urls.pop())));',
  flushed('pending.length >= 8', FLUSH),
  flushed('pending.length % 8 === 0', 'await Promise.all(pending.splice(0));'),
  flushed('8 <= pending.length || done', 'await Promise.all(pending); pending.length = 0;'),
  flushed('pending.length >= size', 'rows.push(...(await Promise.all(pending))); pending = [];'),
  flushed('pending.length > 8', 'await Promise.all(pending.splice(0, pending.length));'),
  `const { rows } = await client.list({ limit: 50 });\n${sent('rows')}`,
  `const [orders] = await repository.findAndCount({ take: PAGE });\n${sent('orders')}`,
  `const page = await client.list({ limit });\n${sent('page.items')}`,
  sent('(await db.select().from(orders).limit(20))'),
  sent('(await store.find({ take: 5 })).filter(Boolean)'),
  sent('(await store.find({ take: 5 }).then((rows) => rows))'),
  sent('Object.values(config.hosts)'),
  sent('Object.values(config.hosts ?? { main: "https://a.test" })'),
  sent('(await db.select()!.limit(20))'),
  flushed('pending.length >= 8', `const next = () => wait(); ${FLUSH} next();`),
  sent('this.configService.get("hosts")'),
  sent('config.getConfig("a").getStringArray("b")'),
  sent('(process.env.HOSTS ?? "").split(",")'),
  sent('JSON.parse(process.env.HOSTS)'),
  `const { hosts } = this.config;\n${sent('hosts')}`,
  `const text = process.env.HOSTS;\nconst hosts = text.split(",").map((host) => host.trim());\n${sent('hosts')}`,
  uploads('{ avatar: string }'),
  uploads('Partial<Form> | undefined', 'type Form = { avatar: string };'),
  uploads('Form & Base', 'interface Base { id: string } interface Form extends Base {}'),
];

const REPORTED = [
  capped('Math.min(others.length, urls.length)'),
  capped('Math.max(8, urls.length)'),
  'await Promise.all(Array.from({ length: Math.min(urls.length, others.length) }, () => fetch(urls.pop())));',
  inLoop('for (const part of mergeBatches(urls, others))', 'part'),
  inLoop('for (const part of chunkBy(urls, (url) => url.host))', 'part'),
  inLoop('for (const part of toChunks(urls, urls.length))', 'part'),
  inLoop('for (const part of toChunks(urls, Math.ceil(urls.length / 8)))', 'part'),
  inLoop('for (const part of toChunks(urls))', 'part'),
  inLoop('for (const part of this.toChunks(urls))', 'part'),
  'const parts = toChunks(urls, 20);\nawait Promise.all(parts.map((part) => Promise.all(part.map((item) => fetch(item)))));',
  'const parts = toChunks(urls, 20);\nparts.forEach(async (part) => { await Promise.all(part.map((item) => fetch(item))); });',
  [
    'const pending = [];',
    'for (const part of toChunks(urls, 20)) {',
    '  for (const url of part) pending.push(fetch(url));',
    '}',
    'await Promise.all(pending);',
  ].join('\n'),
  flushed('pending.length >= 8', 'await Promise.race(pending); pending = [];'),
  flushed('pending.length >= 8', 'await Promise.all(pending);'),
  flushed('pending.length >= 8', 'pending = [];'),
  flushed('pending.length >= 8', 'await wait(pending.length); pending = [];'),
  flushed('pending.length >= urls.length', FLUSH),
  flushed('pending.length >= most', FLUSH),
  flushed('done', FLUSH),
  flushed('others.length >= 8', FLUSH),
  sent('(await store.find({ take: undefined }))'),
  sent('(await store.find({ where: { limit: 5 } }))'),
  sent('(await store.find({ take: 5 }).flatMap((row) => row.lines))'),
  sent('lodash.take(urls, count)'),
  sent('(await config.repository.findAll())'),
  sent('process.argv'),
  sent('Array.from()'),
  sent('config.getConfig("a")[name]("b")'),
  sent('(await store.find({ take: Number.MAX_SAFE_INTEGER }))'),
  inLoop('for (const [rows] of pages)', 'rows'),
  sent('(config.hosts ?? hosts)'),
  uploads('Record<string, string>'),
  uploads('Map<string, string>'),
  uploads('any'),
  uploads('{}'),
  uploads('{ avatar: string; [name: string]: string }'),
  uploads('Form', 'interface Form extends Unknown { avatar: string }'),
  uploads('Form', 'type Form = { [Key in Names]: string };'),
  'export async function upload(urls: { map(run: unknown): Promise<void>[] }) {\n  await Promise.all(urls.map((item) => fetch(item)));\n}',
  inLoop('for (const [host, rows] of groups)', 'rows'),
];

typescriptRuleTester().run('unbounded-fan-out at the edges of each limit', rule, {
  valid: SILENT,
  invalid: REPORTED.map((code) => ({
    code,
    errors: (code.match(/Promise\.all\(pending\)/gu) ?? ['one']).map(() => unbounded),
  })),
});
