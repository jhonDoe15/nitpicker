import { rule as ioInLoop } from '../no-io-in-loop.mts';
import { IO_PACKAGES } from '../../../test-support/projects/io-packages.mts';
import { typedIoProject } from '../../../test-support/projects/typed-io-project.mts';

const PACKAGES = {
  '@prisma/client': IO_PACKAGES['@prisma/client'],
  '@supabase/supabase-js': [
    'type Answer = { data: any; error: any; status: number };',
    'export interface SupabaseClient {',
    '  rpc(name: string, values?: object): Promise<Answer>;',
    '}',
  ].join('\n'),
};
const HEADER = [
  "import type { SupabaseClient } from '@supabase/supabase-js';",
  "import type { PrismaClient } from '@prisma/client';",
  'declare const prisma: PrismaClient;',
  'declare const db: SupabaseClient;',
  'declare const dbs: SupabaseClient[];',
  'declare const day: string;',
  'declare const days: string[];',
  'declare const limit: number;',
  'declare function use(...values: unknown[]): any;',
].join('\n');
const THREE = 'for (let attempt = 0; attempt < 3; attempt++)';
const ADD = 'const { data, error } = await db.rpc("add", { day });';

const { tester, typed } = typedIoProject('attempt-loops', '', {}, PACKAGES);

const SILENT = [
  ['leaves without an error', `${THREE} { ${ADD} if (!error) { return data; } }`],
  ['leaves when the error is empty', `${THREE} { ${ADD} if (error === null) { break; } }`],
  ['finds no error on the right', `${THREE} { ${ADD} if (null === error) { break; } }`],
  [
    'leaves unless one known error comes',
    `${THREE} { ${ADD} if (error?.code !== "23505") return data; }`,
  ],
  [
    'counts the rows of a tagged query',
    `${THREE} { const added = await prisma.$executeRaw\`insert into days values (${'${day}'})\`; if (added) return; }`,
  ],
  ['leaves with an answer', `${THREE} { ${ADD} if (data && !error) return data; }`],
  [
    'leaves in the other branch',
    `${THREE} { ${ADD} if (error) { use(attempt); } else { return; } }`,
  ],
  [
    'keeps the error of the last attempt',
    `let last; ${THREE} { const res = await db.rpc("add", { day }); if (!res.error) return; last = res.error; } throw last;`,
  ],
  [
    'goes on after one known error and ends otherwise',
    `${THREE} { ${ADD} if (error) { if (error.code === "23505" && attempt < 2) continue; throw error; } return data; }`,
  ],
  [
    'reads the last number again before each attempt',
    `${THREE} { const { data: last } = await db.rpc("last"); const { error } = await db.rpc("add", { n: last.n + 1 }); if (error) { continue; } return; }`,
  ],
  [
    'reads the number again and leaves early',
    `${THREE} { const { data: last } = await db.rpc("last"); const next = last.n + 1; const { error } = await db.rpc("add", { next }); if (!error) { return next; } }`,
  ],
  [
    'counts in the body',
    `let tries = 0; while (tries < limit) { ${ADD} if (!error) break; tries = tries + 1; }`,
  ],
  ['counts down', `let left = 3; while (left-- > 0) { ${ADD} if (!error) break; }`],
  [
    'looks for a code that is free',
    `${THREE} { const code = Math.random().toString(36); const { data } = await db.rpc("find", { code }); if (!data) return code; }`,
  ],
  [
    'looks for a code and ends unless it is taken',
    `${THREE} { const code = Math.random().toString(36); const { data } = await db.rpc("find", { code }); if (data) { continue; } return code; }`,
  ],
  [
    'tests the answer in place',
    `${THREE} { if ((await db.rpc("add", { day })).data) { return; } }`,
  ],
  [
    'leaves on a good status',
    `${THREE} { ${ADD.replace('error', 'status')} if (status === 200) return data; }`,
  ],
  [
    'reads the last number from a list of one',
    `${THREE} { const { data: last } = await db.rpc("last"); const { error } = await db.rpc("add", { n: last[0].n + 1 }); if (!error) return; }`,
  ],
];
const REPORTED = [
  [
    'the query takes an item that another counter picks',
    `let at = 0; ${THREE} { const each = days[at]; at += 1; const { error } = await db.rpc("add", { each }); if (!error) return; }`,
  ],
  [
    'the query takes the counter',
    `${THREE} { const { error } = await db.rpc("add", { attempt }); if (!error) return; }`,
  ],
  [
    'the query takes a value made of the counter',
    `${THREE} { const at = days[attempt]; const { error } = await db.rpc("add", { at }); if (!error) return; }`,
  ],
  [
    'the client is picked by the counter',
    `${THREE} { const { error } = await dbs[attempt].rpc("add"); if (!error) return; }`,
  ],
  [
    'the query takes the next item of a queue',
    `${THREE} { const at = days.shift(); const { error } = await db.rpc("add", { at }); if (!error) return; }`,
  ],
  ['leaves on an error', `for (let i = 0; i < limit; i++) { ${ADD} if (error) { return; } }`],
  [
    'leaves on a missing answer',
    `for (let i = 0; i < limit; i++) { ${ADD} if (!data) { return; } }`,
  ],
  [
    'leaves on an error or a missing answer',
    `for (let i = 0; i < limit; i++) { ${ADD} if (error || !data) { return; } }`,
  ],
  [
    'takes jobs until none is left',
    `for (let i = 0; i < limit; i++) { const { data: job } = await db.rpc("claim"); if (!job) { return; } use(job); }`,
  ],
  [
    'takes jobs and ends when none is left',
    `for (let i = 0; i < limit; i++) { const { data: job } = await db.rpc("claim"); if (job) { use(job); continue; } break; }`,
  ],
  [
    'uses each answer before it leaves',
    `for (let i = 0; i < limit; i++) { ${ADD} use(data); if (data.last) { return; } }`,
  ],
  ['has no block', `${THREE} await db.rpc("add", { day });`],
  ['never leaves early', `${THREE} { ${ADD} use(error); }`],
  ['walks a list', `for (let i = 0; i < days.length; i++) { ${ADD} if (!error) { return; } }`],
  ['has no limit', `while (limit > 0) { ${ADD} if (!error) { return; } }`],
  [
    'leaves for another reason',
    `for (let i = 0; i < limit; i++) { await db.rpc("add", { day }); const full = use(); if (full) { return; } }`,
  ],
  [
    'only an inner loop is left',
    `for (let i = 0; i < limit; i++) { ${ADD} for (const each of days) { if (!error) { break; } use(each); } }`,
  ],
  [
    'attempts for each item',
    `for (const each of days) { ${THREE} { const { error } = await db.rpc("add", { each }); if (!error) break; } }`,
  ],
  [
    'an attempt for each item of a list',
    `for (const each of days) { const { error } = await db.rpc("add", { each }); if (!error) break; }`,
  ],
];

function cased([name = '', statements = '']: readonly string[]) {
  return { name, ...typed(`${HEADER}\nexport async function run() { ${statements} }`) };
}

tester.run('no-io-in-loop with attempts that end on a returned answer', ioInLoop, {
  valid: SILENT.map(cased),
  invalid: REPORTED.map((row) => ({ ...cased(row), errors: [{ messageId: 'query' }] })),
});
