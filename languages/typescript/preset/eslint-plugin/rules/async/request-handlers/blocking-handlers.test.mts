import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { reported, silent } from '../../collections/costly-forms/forms/marked-cases.mts';
import { rule } from '../no-sync-node-api-in-async.mts';

const tester = typescriptRuleTester();
const FS = "import { readFileSync } from 'node:fs';";
const READ = '`await readFile()` from "node:fs/promises"';

const blocking = (api: string, alternative: string, context = 'a request handler') => ({
  messageId: 'blocking',
  data: { api, context, alternative },
});
const read = blocking('readFileSync', READ);

tester.run('no-sync-node-api-in-async: handlers registered in another file', rule, {
  valid: [
    silent(
      'the web types without an import from a framework',
      `${FS}
export function key(request: Request, response: Response) { return readFileSync('key.pem'); }`,
    ),
    silent(
      'types with the same names from the project',
      `${FS}
import type { Request, Response } from './mail';
export function send(request: Request, response: Response) { response.send(readFileSync('a')); }`,
    ),
    silent(
      'a function that only takes a request',
      `${FS}
import type { Request } from 'express';
export function language(request: Request) { return readFileSync(request.path); }`,
    ),
    silent(
      'the file is read when the handler is made',
      `${FS}
import type { RequestHandler } from 'express';
export function page(path: string): RequestHandler {
  const text = readFileSync(path, 'utf8');
  return (request, response) => { response.send(text); };
}`,
    ),
    silent(
      'a listener inside the handler',
      `${FS}
import type { Request, Response } from 'express';
export function page(request: Request, response: Response) {
  request.on('close', () => readFileSync('a'));
}`,
    ),
    silent(
      'a status file written by a timer',
      `import { writeFileSync } from 'node:fs';
export const start = (state: State) => setInterval(() => writeFileSync('state.json', text(state)), 1000);`,
    ),
  ],
  invalid: [
    reported(
      'an exported Express handler',
      `${FS}
import type { Request, Response } from 'express';
export function page(_request: Request, response: Response): void {
  response.send(«readFileSync('home.html', 'utf8'));
}`,
      read,
    ),
    reported(
      'Express middleware with renamed types',
      `${FS}
import { type NextFunction as Next, type Request as Req, type Response as Res } from 'express';
export const maintenance = (request: Req, response: Res, next: Next) => {
  if («readFileSync('flag', 'utf8') === 'on') response.sendStatus(503);
  else next();
};`,
      read,
    ),
    reported(
      'types read from the namespace',
      `${FS}
import express from 'express';
export function page(request: express.Request, response: express.Response) {
  response.send(«readFileSync('home.html'));
}`,
      read,
    ),
    reported(
      'a constant typed as a handler',
      `${FS}
import type { RequestHandler } from 'express';
export const page: RequestHandler = (request, response) => {
  response.send(«readFileSync('home.html'));
};`,
      read,
    ),
    reported(
      'a handler that a function returns',
      `${FS}
import type { RequestHandler } from 'express';
export function page(path: string): RequestHandler {
  return (request, response) => { response.send(«readFileSync(path)); };
}`,
      read,
    ),
    reported(
      'a Fastify handler',
      `${FS}
import type { FastifyReply, FastifyRequest } from 'fastify';
export function page(request: FastifyRequest, reply: FastifyReply) {
  reply.send(«readFileSync('home.html'));
}`,
      read,
    ),
    reported(
      'a Next.js API route',
      `${FS}
import type { NextApiRequest, NextApiResponse } from 'next';
export default function handler(request: NextApiRequest, response: NextApiResponse) {
  response.send(«readFileSync('home.html'));
}`,
      read,
    ),
  ],
});

tester.run('no-sync-node-api-in-async: password hashes', rule, {
  valid: [
    silent(
      'the asynchronous form',
      `import bcrypt from 'bcrypt';
export async function check(password: string, hash: string) { return bcrypt.compare(password, hash); }`,
    ),
    silent(
      'a hash made when the file loads',
      `import bcrypt from 'bcrypt';
const FALLBACK = bcrypt.hashSync('none', 10);
export async function fallback() { return FALLBACK; }`,
    ),
    silent(
      'a method with the same name on another object',
      `import { store } from './store';
export async function check(password: string) { return store.compareSync(password); }`,
    ),
  ],
  invalid: [
    reported(
      'bcrypt in an async function',
      `import bcrypt from 'bcrypt';
export async function check(password: string, hash: string) {
  return «bcrypt.compareSync(password, hash);
}`,
      blocking('compareSync', '`await compare()` from "bcrypt"', 'an async function'),
    ),
    reported(
      'bcryptjs in a method',
      `import { genSaltSync, hashSync } from 'bcryptjs';
export class Accounts {
  async register(password: string) { return «hashSync(password, «genSaltSync(12)); }
}`,
      blocking('hashSync', '`await hash()` from "bcryptjs"', 'an async function'),
      blocking('genSaltSync', '`await genSalt()` from "bcryptjs"', 'an async function'),
    ),
  ],
});

tester.run('no-sync-node-api-in-async: a function of the same file that a handler calls', rule, {
  valid: [
    silent(
      'the function is only called when the file loads',
      `${FS}
import type { Request, Response } from 'express';
function template() { return readFileSync('mail.html', 'utf8'); }
const TEXT = template();
export function preview(request: Request, response: Response) { response.send(TEXT); }`,
    ),
    silent(
      'the function keeps the text after the first read',
      `${FS}
import type { Request, Response } from 'express';
let text: string | undefined;
function template() { return (text ??= readFileSync('mail.html', 'utf8')); }
export function preview(request: Request, response: Response) { response.send(template()); }`,
    ),
    silent(
      'the function is handed on, not called',
      `${FS}
import type { Request, Response } from 'express';
function template() { return readFileSync('mail.html', 'utf8'); }
export function preview(request: Request, response: Response) { response.locals.read = template; }`,
    ),
  ],
  invalid: [
    reported(
      'the call sits in the function',
      `${FS}
import type { Request, Response } from 'express';
function template(): string { return «readFileSync('mail.html', 'utf8'); }
export function preview(request: Request, response: Response) { response.send(template()); }`,
      read,
    ),
    reported(
      'an async function calls it',
      `${FS}
const settings = () => «readFileSync('settings.json', 'utf8');
export async function load(id: string) { return pick(settings(), id); }`,
      blocking('readFileSync', READ, 'an async function'),
    ),
  ],
});
