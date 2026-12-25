import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import {
  reported,
  silent,
} from '../../collections/costly-forms/forms/test-support/marked-cases.mts';
import { rule } from '../no-sync-node-api-in-async.mts';

const tester = typescriptRuleTester();
const FS = "import { readFileSync } from 'node:fs';";
const EXPRESS = "import type { Request, Response } from 'express';";
const read = {
  messageId: 'blocking',
  data: {
    api: 'readFileSync',
    context: 'a request handler',
    alternative: '`await readFile()` from "node:fs/promises"',
  },
};
const TEMPLATE = "function template() { return «readFileSync('mail.html', 'utf8'); }";
const PLAIN_TEMPLATE = TEMPLATE.replace('«', '');

tester.run('no-sync-node-api-in-async: a handler that calls through functions of the file', rule, {
  valid: [
    silent(
      'the handler keeps what it read',
      `${FS}
${EXPRESS}
let page: string | undefined;
export function preview(request: Request, response: Response) {
  page ??= readFileSync('mail.html', 'utf8');
  response.send(page);
}`,
    ),
    silent(
      'the chain starts in an async function that is no handler',
      `${FS}
${PLAIN_TEMPLATE}
const mail = () => template();
export async function send(to: string) { return post(to, mail()); }`,
    ),
    silent(
      'a function on the way keeps the result',
      `${FS}
${EXPRESS}
${PLAIN_TEMPLATE}
let page: string | undefined;
function cached() { if (!page) page = template(); return page; }
export function preview(request: Request, response: Response) { response.send(cached()); }`,
    ),
    silent(
      'functions that only call each other',
      `${FS}
${PLAIN_TEMPLATE}
function first(n: number): string { return n > 0 ? second(n - 1) : template(); }
function second(n: number): string { return first(n); }`,
    ),
  ],
  invalid: [
    reported(
      'through another function',
      `${FS}
${EXPRESS}
${TEMPLATE}
const mail = (name: string) => greet(name, template());
export function preview(request: Request, response: Response) { response.send(mail('a')); }`,
      read,
    ),
    reported(
      'through an async function',
      `${FS}
${EXPRESS}
${TEMPLATE}
async function mail() { return wrap(template()); }
export async function preview(request: Request, response: Response) { response.send(await mail()); }`,
      read,
    ),
    reported(
      'from an async route handler',
      `${FS}
import express from 'express';
const app = express();
${TEMPLATE}
app.get('/', async (request, response) => { response.send(await wrap(template())); });`,
      read,
    ),
  ],
});
