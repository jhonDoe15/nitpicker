import { readFileSync, writeFileSync } from 'node:fs';
import express, { type NextFunction, type Request as Req, type Response, type RequestHandler, type ErrorRequestHandler } from 'express';
import type { FastifyReply, FastifyRequest } from 'fastify';
import type { NextApiHandler, NextApiRequest, NextApiResponse } from 'next';
import type { Mail } from './mail';
import bcrypt from 'bcrypt';
import { genSaltSync, hashSync } from 'bcryptjs';

export function a(_request: Req, response: Response, next: NextFunction) { response.send(readFileSync('a')); }
export function b(request: express.Request, response: express.Response) { response.send(readFileSync('b')); }
export const c: RequestHandler = (request, response) => { response.send(readFileSync('c')); };
export function d(path: string): RequestHandler { return (request, response) => { response.send(readFileSync(path)); }; }
export const d2 = (path: string): ErrorRequestHandler => (error, request, response, next) => { response.send(readFileSync(path)); };
export function e(request: FastifyRequest, reply: FastifyReply) { reply.send(readFileSync('e')); }
export default function f(request: NextApiRequest, response: NextApiResponse) { response.send(readFileSync('f')); }
export const g = ((request, response) => response.send(readFileSync('g'))) satisfies NextApiHandler;
export class H { handle: RequestHandler = (request, response) => { response.send(readFileSync('h')); }; page(request: Req & { user: Mail }, response: Response) { readFileSync('i'); } }
export function only(request: Req) { return readFileSync('j'); }
export function made(path: string): RequestHandler { const text = readFileSync(path); return (request, response) => { response.send(text); }; }
export function web(request: Request, response: globalThis.Response) { return readFileSync('k'); }

export async function check(password: string, hash: string) { return bcrypt.compareSync(password, hash); }
export class Accounts { async register(password: string) { return hashSync(password, genSaltSync(12)); } }
const FALLBACK = bcrypt.hashSync('none', 10);

function template(): string { return readFileSync('t', 'utf8'); }
const TEXT = template();
let cached: string | undefined;
let raw: string;
const store = new Map<string, string>();
function kept() { return (cached ??= readFileSync('u', 'utf8')); }
function assigned() { if (!raw) raw = readFileSync('v', 'utf8'); return raw; }
function mapped(key: string) { store.set(key, readFileSync(key, 'utf8')); }
function handed() { return readFileSync('w'); }
const settings = () => readFileSync('x', 'utf8');
function mapsIt(list: string[]) { return list.map((item) => readFileSync(item)); }
function lazy() { return readFileSync('y'); }
function twice() { return inner(); }
function inner() { return readFileSync('z'); }
export function use(request: Req, response: Response) {
  response.send(template() + kept() + assigned());
  mapped('a');
  response.locals.read = handed;
  cached ??= lazy();
  mapsIt([]);
  twice();
  writeFileSync('log', 'x');
}
export async function load(id: string) { const local = () => readFileSync(id); return [settings(), local()]; }
export const start = (state: object) => setInterval(() => writeFileSync('state.json', JSON.stringify(state)), 1000);
function deep() { return readFileSync('aa'); }
const shallow = () => deep();
async function awaited() { return inAsync(); }
function inAsync() { return readFileSync('bb'); }
function fromRoute() { return readFileSync('cc'); }
let page: Buffer | undefined;
function behindCache() { return readFileSync('dd'); }
function cache() { if (!page) page = behindCache(); return page; }
function never() { return readFileSync('ee'); }
export async function send() { return never(); }
function round(n: number): unknown { return n > 0 ? square(n - 1) : readFileSync('ff'); }
function square(n: number): unknown { return round(n); }
const app = express();
app.get('/', async (request, response) => { response.send(fromRoute()); });
export async function chain(request: Req, response: Response) { response.send([shallow(), await awaited(), cache()]); }
let kept: string | undefined;
export function keeps(request: Req, response: Response) { kept ??= readFileSync('gg', 'utf8'); response.send(kept); }
export async function asyncKeeps(request: Req, response: Response) { kept ||= readFileSync('hh', 'utf8'); response.send(kept); }
export async function elsewhere() { kept ??= readFileSync('ii', 'utf8'); return kept; }
