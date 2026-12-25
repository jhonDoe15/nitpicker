import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { missing, timeoutRule as rule } from './test-support/timeout-rule.mts';

function superagent(body: string): string {
  return `import superagent from "superagent";\nexport async function run(url, limits, more) {\n  ${body}\n}`;
}

function get(address: string, body = 'https.get(url, (res) => res.resume());'): string {
  return `import https from "node:https";\nexport function get(${address}) {\n  ${body}\n}`;
}

function got(options: string): string {
  return `import got from "got";\nexport const run = (url, more) => got(url, ${options});`;
}

const SILENT = [
  superagent('return superagent.get(url);'),
  superagent('await superagent.get(url).use(limits);'),
  superagent('await superagent.get(url).timeout(limits);'),
  superagent('await superagent.get(url).timeout({ deadline: 5000 });'),
  superagent('await superagent.get(url).timeout({ ...limits });'),
  superagent('const request = superagent.get(url); more(request); await request;'),
  superagent('const request = superagent.get(url); if (more) request.timeout(5); await request;'),
  superagent('const request = superagent.get(url); request.set("a", "b");'),
  superagent('superagent.get(url);'),
  superagent('var first = superagent.get(url); var second = first; var first = second;'),
  superagent('await superagent.agent().get(url);'),
  get('url: string | undefined'),
  get('{ url }: { url: string }'),
  get('url: Address'),
  get('unused: string', 'https.get(address, (res) => res.resume());'),
  get('url: string', 'https.get(url, { timeout: 5000 }, (res) => res.resume());'),
  got('{ timeout: { ...more } }'),
  got('{ timeout: { connect: 1000 }, signal: more }'),
  got('{ timeout: undefined, signal: more }'),
  got('{ timeout: more }'),
  'const self = this;\nexport const run = (user) => self.fetch(user);',
  'export const run = (window, url) => window.fetch(url);',
];

const REPORTED = [
  [superagent('await superagent.del(url).timeout({});'), 'superagent.del()'],
  [superagent('await superagent.head(url).timeout({ response: 0 });'), 'superagent.head()'],
  [superagent('return superagent.get(url).then((answer) => answer.body);'), 'superagent.get()'],
  [superagent('await (superagent.get(url) as Promise<unknown>);'), 'superagent.get()'],
  [superagent('const request = superagent.put(url); request.end(more);'), 'superagent.put()'],
  ['const agent = require("superagent");\nagent.patch("/a").end(done);', 'superagent.patch()'],
  [get('url: string = "https://api.test"'), 'http.get()'],
  [get('path: string', 'const url: URL = make(path); https.get(url, () => {});'), 'http.get()'],
  [get('path: string', 'https.get(new URL(path), (res) => res.resume());'), 'http.get()'],
  [got('{ timeout: {} }'), 'got()'],
  [got('{ timeout: { lookup: 100, send: 1000 }, signal: undefined }'), 'got()'],
  ['export const run = (url) => self.fetch(url);', 'fetch()'],
  [
    'import { window } from "./window";\nexport const run = (url) => window["fetch"](url);',
    'fetch()',
  ],
] as const;

typescriptRuleTester().run('require-http-timeout at the edges of each client', rule, {
  valid: SILENT,
  invalid: REPORTED.map(([code, call]) => ({ code, errors: missing(call) })),
});

const filename = 'src/shop.ts';
const options = [{ fetch: 'server-code' }];
const FILES = 'import fs from "fs";';
const load = 'export const load = (url) => fetch(url);';

typescriptRuleTester().run('require-http-timeout at the edges of server code', rule, {
  valid: [
    `import { type Request } from "express";\nexport const load = (from: Request, url) => fetch(url);`,
    `import { Request } from "express";\nexport const load = (from: Request, url) => fetch(url);`,
    `import fs from "fs";\nexport const load = (url) => (typeof window === "undefined" ? fs.read(url) : fetch(url));`,
    `import { join } from "path";\n${load}`,
    `import { hc } from "hono/client";\n${load}`,
    `import os from "os-browserify";\n${load}`,
    `${FILES}\nexport const like = () => fetch("/api/like", { method: "POST" });`,
    `${FILES}\nexport const like = (id) => fetch(\`/api/like?id=\${id}\`);`,
    `${FILES}\nconst LIKES = "/api/likes/";\nexport const like = (id) => fetch(LIKES + id + "/add");`,
    `${FILES}\nconst isPage = "window" in globalThis;\n${load}`,
    `${FILES}\nexport const load = (url) => (globalThis.window ? fetch(url) : fs.read(url));`,
    `${FILES}\nexport const like = () => fetch(new Request("/api/like", { method: "POST" }));`,
  ].map((code) => ({ code, filename, options })),
  invalid: [
    { code: `import { lookup } from "dns/promises";\n${load}` },
    { code: `const http = require("http");\n${load}` },
    { code: `import { type Request, json } from "express";\n${load}` },
    { code: load, filename: 'pages/api/orders/index.ts' },
    { code: load, filename: 'app/route.js' },
    { code: load, options: [{ fetch: true }] },
    { code: 'export const load = () => fetch("/api/orders");', options: [{ fetch: true }] },
    { code: `${FILES}\nexport const load = () => fetch("//api.test/orders");` },
    { code: `${FILES}\nexport const load = (host) => fetch(\`\${host}/orders\`);` },
    { code: `${FILES}\nexport const load = (host) => fetch(host + "/orders");` },
    {
      code: `${FILES}\nexport const load = (url) => fetch(url, { keepalive: !(url.length > 5) });`,
    },
    {
      code: `${FILES}\nconst a = b + "x";\nconst b = a + "y";\nexport const load = () => fetch(a);`,
    },
    { code: `${FILES}\nexport const load = (host) => fetch(new Request(host));` },
    { code: `${FILES}\nglobalThis.window = makeWindow();\n${load}` },
    { code: `${FILES}\nconst found = globalThis.config ?? "window" in settings;\n${load}` },
  ].map((one) => ({ filename, options, ...one, errors: missing('fetch()') })),
});
