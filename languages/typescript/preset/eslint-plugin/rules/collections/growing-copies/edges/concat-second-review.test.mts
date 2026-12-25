import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../../no-accumulator-concat.mts';

const tester = typescriptRuleTester();

tester.run('no-accumulator-concat: what the second review found', rule, {
  valid: [
    {
      name: 'field cut in a method',
      code: `export class P { buf = Buffer.alloc(0); constructor(s: any) { s.on('data', (c: Buffer) => { this.buf = Buffer.concat([this.buf, c]); this.read(); }); } read() { this.buf = this.buf.subarray(4); } }`,
    },
    {
      name: 'small header',
      code: `export async function f(s: AsyncIterable<Buffer>) { let buf = Buffer.alloc(0); for await (const c of s) { buf = Buffer.concat([buf, c]); if (buf.length >= 24) break; } return buf; }`,
    },
  ],
  invalid: [
    {
      name: 'bytes, chunk checked for empty',
      code: `export function f(s: any) { let buf = Buffer.alloc(0); s.on('data', (c: Buffer) => { buf = Buffer.concat([buf, c]); }); s.on('end', () => done(buf)); }`,
      errors: [{ messageId: 'joinBytes' }],
    },
    {
      name: 'bytes, total checked against zero',
      code: `export async function f(s: AsyncIterable<Buffer>) { let buf = Buffer.alloc(0); for await (const c of s) { if (buf.length > 0) log('more'); buf = Buffer.concat([buf, c]); } return buf; }`,
      errors: [{ messageId: 'joinBytes' }],
    },
    {
      name: 'bytes, field set in the constructor',
      code: `export class P { buf: Buffer; constructor(s: any) { this.buf = Buffer.alloc(0); s.on('data', (c: Buffer) => { this.buf = Buffer.concat([this.buf, c]); }); s.on('end', () => this.done(this.buf)); } done(b: Buffer) {} }`,
      errors: [{ messageId: 'joinBytes' }],
    },
    {
      name: 'bytes with an upper limit',
      code: `export async function f(s: AsyncIterable<Buffer>) { let buf = Buffer.alloc(0); for await (const c of s) { buf = Buffer.concat([buf, c]); if (buf.length > 10_000_000) throw new Error('big'); } return buf; }`,
      errors: [{ messageId: 'joinBytes' }],
    },
    {
      name: 'two parsers in one file with their own local',
      code: `export function f(s: any) { let buf = Buffer.alloc(0); s.on('data', (c: Buffer) => { buf = Buffer.concat([buf, c]); }); s.on('end', () => done(buf)); } export function g(s: any) { let buf = Buffer.alloc(0); s.on('data', (c: Buffer) => { buf = Buffer.concat([buf, c]); buf = cut(buf); }); }`,
      errors: [{ messageId: 'joinBytes' }],
    },
    {
      name: 'map copied for one entry',
      code: `export function f(xs: X[]) { let m = new Map(); for (const x of xs) { const n = new Map(m); n.set(x.id, x); m = n; } return m; }`,
      errors: [{ messageId: 'loopCopy' }],
    },
    {
      name: 'first value set after the declaration',
      code: `export function f(s: any, first: string) { let buf: Buffer; buf = Buffer.from(first); s.on('data', (c: Buffer) => { buf = Buffer.concat([buf, c]); }); s.on('end', () => done(buf)); }`,
      errors: [{ messageId: 'joinBytes' }],
    },
    {
      name: 'whole result object starts in another method',
      code: `export class P { buf = Buffer.alloc(0); constructor(s: any) { s.on('data', (c: Buffer) => { this.buf = Buffer.concat([this.buf, c]); }); } }`,
      errors: [{ messageId: 'joinBytes' }],
    },
  ],
});
