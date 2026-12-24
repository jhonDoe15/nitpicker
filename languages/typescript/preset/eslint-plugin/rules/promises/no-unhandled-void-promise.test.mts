import { randomUUID } from 'node:crypto';
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll } from 'vitest';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-unhandled-void-promise.mts';

const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-void-promise-')));
writeFileSync(
  path.join(root, 'tsconfig.json'),
  JSON.stringify({
    compilerOptions: {
      strict: true,
      allowJs: true,
      checkJs: true,
      module: 'esnext',
      moduleResolution: 'bundler',
      noEmit: true,
      types: [],
      lib: ['ES2022', 'ESNext.Disposable'],
    },
    include: ['src'],
  }),
);
mkdirSync(path.join(root, 'src'));
writeFileSync(
  path.join(root, 'src/jobs.ts'),
  [
    'declare function report(id: string): Promise<void>;',
    'declare const logger: { error(value: unknown): void };',
    'export async function sendReport(id: string): Promise<void> {',
    '  try { await report(id); } catch (error) { logger.error({ error }); }',
    '}',
    'export async function sendRaw(id: string): Promise<void> { await report(id); }',
    'export function runDetached(task: () => Promise<void>): Promise<void> { return task(); }',
  ].join('\n'),
);

const queryCore = path.join(root, 'node_modules/@tanstack/query-core');
mkdirSync(queryCore, { recursive: true });
writeFileSync(
  path.join(queryCore, 'package.json'),
  JSON.stringify({ name: '@tanstack/query-core', types: 'index.d.ts' }),
);
writeFileSync(
  path.join(queryCore, 'index.d.ts'),
  [
    'export declare class QueryClient {',
    '  invalidateQueries(filters?: { queryKey?: unknown[] }): Promise<void>;',
    '  fetchQuery(options: { queryKey: unknown[] }): Promise<unknown>;',
    '}',
  ].join('\n'),
);

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const tester = typescriptRuleTester({ project: './tsconfig.json', tsconfigRootDir: root });

const PRELUDE = [
  'declare function report(id: string): Promise<void>;',
  'declare function count(): number;',
  'declare const logger: { error(value: unknown): void; flush(): Promise<void> };',
].join('\n');

type TypedOptions = {
  invalid?: boolean;
  options?: { runners: string[] }[];
  extension?: string;
};

type ValidCase = { filename: string; code: string; options?: { runners: string[] }[] };

type InvalidCase = ValidCase & { errors: { messageId: string }[] };

function typed(body: string, settings: TypedOptions & { invalid: true }): InvalidCase;
function typed(body: string, settings?: TypedOptions): ValidCase;
function typed(
  body: string,
  { invalid = false, options, extension = 'ts' }: TypedOptions = {},
): ValidCase | InvalidCase {
  const file = path.join(root, `src/case-${randomUUID()}.${extension}`);
  const code = extension === 'ts' ? `${PRELUDE}\n${body}` : body;
  writeFileSync(file, code);
  return {
    filename: file,
    code,
    ...(options === undefined ? {} : { options }),
    ...(invalid ? { errors: [{ messageId: 'unhandledVoidPromise' }] } : {}),
  };
}

const catching = (body: string) =>
  `async function send(id: string) { try { ${body} } catch (error) { logger.error(error); } }`;

tester.run('no-unhandled-void-promise', rule, {
  valid: [
    typed(
      `class Reports { ${catching('await report(id);').replace('async function', 'async')} }\nexport function start(reports: Reports | undefined) { void reports?.send('a'); void reports?.['send']('a'); void reports?.['send' as const]('a'); }`,
    ),
    typed(
      'const send = (async (id: string) => { try { await report(id); } catch (error) { logger.error(error); } });\nexport function start() { void send("a"); }',
    ),
    typed(`${catching('await report(id);')}\nexport function start() { void send('a'); }`),
    typed(
      'export function start() { void (async () => { try { await report("a"); } catch (error) { logger.error(error); } })(); }',
    ),
    typed(
      "import { sendReport } from './jobs';\nexport function start() { void sendReport('a'); }",
    ),
    typed(
      "import { runDetached } from './jobs';\nexport function start() { void runDetached(() => report('a')); }",
      { options: [{ runners: ['runDetached'] }] },
    ),
    typed(
      "import * as jobs from './jobs';\nexport function start() { void jobs.runDetached(() => report('a')); }",
      { options: [{ runners: ['runDetached'] }] },
    ),
    typed(
      `class Reports { ${catching('await report(id);').replace('async function', 'async')}\n  start() { void this.send('a'); } }\nexport { Reports };`,
    ),
    typed(
      `class Reports { ${catching('await report(id);').replace('async function', 'async')}\n  start() { void this['send']('a'); } }\nexport { Reports };`,
    ),
    typed(
      `class Reports { ${catching('await report(id);').replace('async function', 'async')}\n  start() { void this['send' as const]('a'); void this[('send')]('a'); void this[\`send\` satisfies string]('a'); } }\nexport { Reports };`,
    ),
    typed('export function start() { void count(); }'),
    typed("export function start() { void report('a').catch((error) => logger.error(error)); }"),
    typed("export function start() { void report('a').then(() => count(), logger.error); }"),
    typed(
      "import { QueryClient } from '@tanstack/query-core';\nexport function start(client: QueryClient) { void client.invalidateQueries({ queryKey: ['a'] }); }",
    ),
    typed('export function start(value: unknown) { void value; }'),
    typed(
      `async function send(id: string) { try { await report(id); } catch (error) { try { await logger.flush(); } catch (flushError) { logger.error(flushError); } } }\nexport function start() { void send('a'); }`,
    ),
    typed(
      `async function send(id: string) { try { return await report(id); } catch (error) { logger.error(error); } }\nexport function start() { void send('a'); }`,
    ),
    typed(
      [
        'async function send() { try { await Promise.resolve(); } catch (error) { console.error(error); } }',
        'export function start() { void send(); }',
      ].join('\n'),
      { extension: 'js' },
    ),
  ],
  invalid: [
    typed(
      `class Reports { async send(id: string) { await report(id); } }\nexport function start(reports: Reports | undefined) { void reports?.['send']('a'); }`,
      { invalid: true },
    ),
    typed(
      `async function send(id: string) { try { count(); } finally { logger.error(id); } }\nexport function start() { void send('a'); }`,
      { invalid: true },
    ),
    typed(
      `async function send(id: string) { try { await report(id); } catch (error) { report('b'); } }\nexport function start() { void send('a'); }`,
      { invalid: true },
    ),
    typed(
      `async function send(id: string) { try { await report(id); } catch (error) { logger.error(error); } finally { logger.flush(); } }\nexport function start() { void send('a'); }`,
      { invalid: true },
    ),
    typed(
      `async function send(id: string) { try { await report(id); } catch (error) { const retry = async () => { await report(id); }; retry(); } }\nexport function start() { void send('a'); }`,
      { invalid: true },
    ),
    typed(
      `async function send(id: string) { try { await report(id); } catch (error) { await using handle = { [Symbol.asyncDispose]: () => report(id) }; logger.error(handle); } }\nexport function start() { void send('a'); }`,
      { invalid: true },
    ),
    typed(
      'let send = async (id: string) => { try { await report(id); } catch (error) { logger.error(error); } };\nsend = async (id: string) => { await report(id); };\nexport function start() { void send("a"); }',
      { invalid: true },
    ),
    typed(
      "class Reports { async send() { await report('a'); } start() { void this['send'](); } }",
      { invalid: true },
    ),
    typed(
      "class Reports { async send() { await report('a'); } start() { void this[('send' as const)](); } }",
      { invalid: true },
    ),
    typed("export function start() { void report('a'); }", { invalid: true }),
    typed("import { sendRaw } from './jobs';\nexport function start() { void sendRaw('a'); }", {
      invalid: true,
    }),
    typed(
      "import { runDetached } from './jobs';\nexport function start() { void runDetached(() => report('a')); }",
      { invalid: true },
    ),
    typed(
      'declare const dynamic: Function;\nexport function start() { void (dynamic() as Promise<void>); }',
      { invalid: true },
    ),
    typed('export function start(job: Promise<void>) { void job; }', { invalid: true }),
    typed(
      "import { QueryClient } from '@tanstack/query-core';\nexport function start(client: QueryClient) { const pick = () => client.invalidateQueries; void pick()(); }",
      { invalid: true },
    ),
    typed(
      'declare const job: (() => Promise<void>) | ((id?: number) => Promise<void>);\nexport function start() { void job(); }',
      { invalid: true },
    ),
    typed('export function start(job: Promise<void> | undefined) { void job; }', { invalid: true }),
    typed("export function start() { void Promise.all([report('a')]); }", { invalid: true }),
    typed("export function start() { void report('a').then(() => count()); }", { invalid: true }),
    typed("export function start() { void report('a').catch(); }", { invalid: true }),
    typed(
      "import { QueryClient } from '@tanstack/query-core';\nexport function start(client: QueryClient) { void client.fetchQuery({ queryKey: ['a'] }); }",
      { invalid: true },
    ),
    typed(
      'declare const client: { invalidateQueries(): Promise<void> };\nexport function start() { void client.invalidateQueries(); }',
      { invalid: true },
    ),
    typed("export function start() { void report('a'); }", {
      invalid: true,
      options: [{ runners: ['runDetached'] }],
    }),
    typed(
      `async function send(id: string) { const key = id.trim(); try { await report(key); } catch (error) { logger.error(error); } }\nexport function start() { void send('a'); }`,
      { invalid: true },
    ),
    typed(
      `async function send(id: string) { try { await report(id); } catch (error) { throw new Error('failed', { cause: error }); } }\nexport function start() { void send('a'); }`,
      { invalid: true },
    ),
    typed(
      `async function send(id: string) { try { await report(id); } catch (error) { await logger.flush(); } }\nexport function start() { void send('a'); }`,
      { invalid: true },
    ),
    typed(
      `async function send(id: string) { try { return report(id); } catch (error) { logger.error(error); } }\nexport function start() { void send('a'); }`,
      { invalid: true },
    ),
    typed(
      `async function send(id: string) { try { await report(id); } catch (error) { logger.error(error); } finally { await logger.flush(); } }\nexport function start() { void send('a'); }`,
      { invalid: true },
    ),
    typed(
      `async function send(id: string) { try { await report(id); } finally { logger.error(id); } }\nexport function start() { void send('a'); }`,
      { invalid: true },
    ),
    typed("export function start() { void (async () => { await report('a'); })(); }", {
      invalid: true,
    }),
    typed(
      'interface Sender { send(id: string): Promise<void> }\nexport function start(sender: Sender) { void sender.send("a"); }',
      { invalid: true },
    ),
    typed(
      [
        'async function send() { await Promise.resolve(); }',
        'export function start() { void send(); }',
      ].join('\n'),
      { invalid: true, extension: 'js' },
    ),
  ],
});

tester.run('no-unhandled-void-promise function shapes', rule, {
  valid: [
    typed(
      'const send = (async <T,>(id: T) => { try { await report(String(id)); } catch (error) { logger.error(error); } })<string>;\nvoid send("a");\nexport {};',
    ),
    typed(
      'void ((async <T,>(id: T) => { try { await report(String(id)); } catch (error) { logger.error(error); } })<string>)("a");\nexport {};',
    ),
    typed(
      `${catching('const later = () => { return report(id); }; await later();')}\nvoid send('a');\nexport {};`,
    ),
  ],
  invalid: [
    typed("function plain(id: string) { return report(id); }\nvoid plain('a');", { invalid: true }),
    typed(
      `${catching('await report(id);').replace('logger.error(error);', 'for await (const item of [1]) { logger.error(item); }')}\nvoid send('a');\nexport {};`,
      { invalid: true },
    ),
    typed(
      'declare const jobs: Record<string, () => Promise<void>>; declare const name: string;\nvoid jobs[name]();',
      { invalid: true },
    ),
  ],
});

typescriptRuleTester().run('no-unhandled-void-promise without types', rule, {
  valid: [{ code: 'export function start(report) { void report(); }' }],
  invalid: [],
});
