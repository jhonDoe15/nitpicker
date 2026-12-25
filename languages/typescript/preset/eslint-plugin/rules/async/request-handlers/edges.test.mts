import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../no-sync-node-api-in-async.mts';

const tester = typescriptRuleTester();
const FS = "import { readFileSync } from 'node:fs';";
const EXPRESS = "import type { Request, Response, RequestHandler } from 'express';";
const READ = "readFileSync('a')";
const handled = (helper: string, call = 'load()') => `${FS}
${EXPRESS}
${helper}
export function page(request: Request, response: Response) { response.send(${call}); }`;
const typed = (code: string) => `${FS}\n${code}`;
const silent = (code: string) => code;
const flagged = (code: string) => ({ code, errors: 1 });

tester.run('no-sync-node-api-in-async: what a followed function keeps', rule, {
  valid: [
    silent(handled(`const cache = new Map();\nconst load = () => { cache.set('a', ${READ}); };`)),
    silent(handled(`class Store { load() {} }\nfunction load() { this.text = ${READ}; }`)),
  ],
  invalid: [
    flagged(handled(`function load() { make().text = ${READ}; }`)),
    flagged(handled(`function load() { return ${READ}; }`, '[1].map(() => load())')),
  ],
});

tester.run('no-sync-node-api-in-async: how a handler type is written', rule, {
  valid: [
    typed(`import express from 'express';
export function page(a: express.core.Request, b: express.core.Response) { return ${READ}; }`),
    typed(`import express from 'express';
export function page(a: other.Request, b: other.Response) { return ${READ}; }`),
    typed(`import { 'Request' as Req } from 'express';
export function page(a: Req) { return ${READ}; }`),
    typed(`${EXPRESS}
export function page(a: Mail, b: Mail) { return ${READ}; }`),
    typed(`${EXPRESS}
export class Page { constructor(private request: Request) { ${READ}; } }`),
    typed(`${EXPRESS}
export const make = (other: RequestHandler): void => use(() => ${READ});`),
    typed(`${EXPRESS}
export function read() { return ${READ}; }`),
  ],
  invalid: [
    flagged(
      typed(`${EXPRESS}
export function page(request: Request & { user: string }, response: Response) { response.send(${READ}); }`),
    ),
    flagged(
      typed(`${EXPRESS}
export const make = (path: string): RequestHandler => (request, response) => { response.send(${READ}); };`),
    ),
    flagged(
      typed(`${EXPRESS}
export const page = ((request, response) => { response.send(${READ}); }) as RequestHandler;`),
    ),
    flagged(
      typed(`${EXPRESS}
export class Pages { show: RequestHandler = (request, response) => { response.send(${READ}); }; }`),
    ),
  ],
});
