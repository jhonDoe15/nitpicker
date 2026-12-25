import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { silent } from '../../costly-forms/forms/test-support/marked-cases.mts';
import { rule } from '../../no-accumulator-concat.mts';

const tester = typescriptRuleTester();

tester.run('no-accumulator-concat: joins and copies that stay short', rule, {
  valid: [
    silent(
      'field buffer cut by another method of the class',
      `export class Parser { private buf = Buffer.alloc(0); constructor(s: Socket) { s.on('data', (c: Buffer) => { this.buf = Buffer.concat([this.buf, c]); this.parse(); }); } private parse() { while (this.buf.length >= 4) { emit(this.buf.subarray(0, 4)); this.buf = this.buf.subarray(4); } } }`,
    ),
    silent(
      'local buffer cut by a function next to the listener',
      `export function read(s: Socket) { let buf = Buffer.alloc(0); const parse = () => { const n = buf.indexOf(10); if (n >= 0) { emit(buf.subarray(0, n)); buf = buf.subarray(n + 1); } }; s.on('data', (c: Buffer) => { buf = Buffer.concat([buf, c]); parse(); }); }`,
    ),
    silent(
      'destructured cut back',
      `export function read(s: Socket) { let rest = Buffer.alloc(0); s.on('data', (c: Buffer) => { rest = Buffer.concat([rest, c]); ({ rest } = split(rest)); }); }`,
    ),
    silent(
      'array destructured cut',
      `export async function read(s: AsyncIterable<Buffer>) { let rest = Buffer.alloc(0); let msgs; for await (const c of s) { rest = Buffer.concat([rest, c]); [msgs, rest] = split(rest); emit(msgs); } }`,
    ),
    silent(
      'one read until the header is whole',
      `export function head(s: Socket, done: Done) { let buf = Buffer.alloc(0); const on = (c: Buffer) => { buf = Buffer.concat([buf, c]); if (buf.length >= 8) { s.off('data', on); done(buf); } }; s.on('data', on); }`,
    ),
    silent(
      'inline header until whole',
      `export function head(s: Socket, done: Done) { let buf = Buffer.alloc(0); s.on('data', (c: Buffer) => { buf = Buffer.concat([buf, c]); if (buf.length < 8) return; s.removeAllListeners(); done(buf); }); }`,
    ),
    silent(
      'property reset through a method',
      `export class Batch { private items: Order[] = []; private flush() { send(this.items); this.items = []; } addAll(os: Order[]) { for (const o of os) { this.items = [...this.items, o]; if (this.items.length > 10) this.flush(); } } }`,
    ),
    silent(
      'set of a set: small states of a fixed list',
      `export function run() { let s = new Set<string>(); for (const k of ['a', 'b']) s = new Set(s).add(k); return s; }`,
    ),
    silent(
      'local copy sent away by callback',
      `export function run(xs: X[], set: Setter) { let cur = new Map<string, X>(); for (const x of xs) { const next = new Map(cur); next.set(x.id, x); set(next); cur = next; } }`,
    ),
    silent(
      'copy only removes',
      `export function run(xs: X[], all: Set<string>) { let left = all; for (const x of xs) { const next = new Set(left); next.delete(x.id); left = next; } return left; }`,
    ),
    silent(
      'message listener: messages are one per event, whole message each',
      `export function run(ws: Socket) { let last = Buffer.alloc(0); ws.on('message', (m: Buffer) => { last = Buffer.concat([last, m]); if (last.length > 100) { save(last); last = Buffer.alloc(0); } }); }`,
    ),
    silent(
      'a buffer started again by another listener',
      `export function run(ws: Socket) { let acc = Buffer.alloc(0); ws.on('data', (m: Buffer) => { acc = Buffer.concat([acc, m]); }); ws.on('flush', () => { save(acc); acc = Buffer.alloc(0); }); }`,
    ),
    silent(
      'until a few bytes are there',
      `export async function head(s: AsyncIterable<Buffer>) { let start = Buffer.alloc(0); let known; for await (const c of s) { if (!known) { start = Buffer.concat([start, c]); if (start.length < 4) continue; known = kind(start); } feed(c); } }`,
    ),
    silent(
      'to a literal number of bytes',
      `export function key(seed: Buffer) { let out = Buffer.alloc(0); while (out.length < 48) out = Buffer.concat([out, hash(seed)]); return out; }`,
    ),
    silent(
      'buffer class of another module',
      `import { Buffer } from 'my-bytes'; export function all(ps: P[]) { let d = none; for (const p of ps) d = Buffer.concat([d, p]); return d; }`,
    ),
  ],
  invalid: [
    {
      name: 'listener: another variable of the same name is written elsewhere',
      code: `export function start() { let data = Buffer.alloc(0); return data; } export function read(s: Socket, done: Done) { let data = Buffer.alloc(0); s.on('data', (c: Buffer) => { data = Buffer.concat([data, c]); }); s.on('end', () => done(data)); }`,
      errors: [{ messageId: 'joinBytes' }],
    },
    {
      name: 'uint8array style',
      code: `export class A { private b = Buffer.alloc(0); async all(s: AsyncIterable<Buffer>) { for await (const c of s) { this.b = Buffer.concat([this.b, c], this.b.length + c.length); } return this.b; } }`,
      errors: [{ messageId: 'joinBytes' }],
    },
    {
      name: 'page after page, up to a large bound',
      code: `export async function all(get: Get) { let tags: T[] = []; for (let page = 1; page < 10000; page++) { const r = await get(page); tags = tags.concat(r.items); if (!r.more) break; } return tags; }`,
      errors: [{ messageId: 'loopConcat' }],
    },
  ],
});
