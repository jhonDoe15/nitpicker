import { randomUUID } from 'node:crypto';
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll } from 'vitest';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './require-error-listener.mts';

const typeRoot = fileURLToPath(new URL('../../../../../../node_modules/@types', import.meta.url));
const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-error-listener-')));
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
      typeRoots: [typeRoot],
      types: ['node'],
      lib: ['ES2022'],
    },
    include: ['src'],
  }),
);
for (const [name, text] of [
  [
    'imapflow',
    'import { EventEmitter } from "node:events"; export declare class ImapFlow extends EventEmitter { connect(): Promise<void>; }',
  ],
  [
    'fastify',
    'import type { Readable } from "node:stream"; export interface Reply { send(body: Readable): Reply; }',
  ],
  [
    'bus',
    'import { EventEmitter } from "node:events"; export declare class Bus extends EventEmitter {}',
  ],
] satisfies [string, string][]) {
  mkdirSync(path.join(root, 'node_modules', name), { recursive: true });
  writeFileSync(path.join(root, 'node_modules', name, 'index.d.ts'), text);
  writeFileSync(
    path.join(root, 'node_modules', name, 'package.json'),
    JSON.stringify({ name, types: 'index.d.ts' }),
  );
}
mkdirSync(path.join(root, 'src'));
writeFileSync(
  path.join(root, 'src/guards.ts'),
  [
    'import type { EventEmitter } from "node:events";',
    'import { pipeline } from "node:stream/promises";',
    'import type { Readable, Writable } from "node:stream";',
    'export function guard(emitter: EventEmitter): void { emitter.on("data", () => {}).on("error", () => {}); }',
    'export function ignore(emitter: EventEmitter): void { emitter.on("data", () => {}); }',
    'export async function copy(input: Readable, output: Writable): Promise<void> { await pipeline(input, output); }',
    'export async function drain(input: Readable): Promise<void> { for await (const chunk of input) { String(chunk); } }',
    'export function each(input: Readable): void { for (const chunk of [input]) { String(chunk); } }',
    'export function relay(emitter: EventEmitter): void { guard(emitter); }',
    'export function inert(emitter: EventEmitter, hooks: ((value: object) => void)[]): void { once(); new Date; emitter.resume?.(); hooks[0](emitter); }',
    'declare function once(): void;',
    'export class Watcher { constructor(private source: EventEmitter) {} start(): void { this.source.on("error", () => {}); } }',
  ].join('\n'),
);

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const tester = typescriptRuleTester({ project: './tsconfig.json', tsconfigRootDir: root });

type TypedCase = { filename: string; code: string };
type ListenerError = { messageId: string; data: { name: string } };

function typed(code: string, name?: undefined, extension?: string): TypedCase;
function typed(
  code: string,
  name: string,
  extension?: string,
): TypedCase & { errors: ListenerError[] };
function typed(
  code: string,
  name?: string,
  extension = 'ts',
): TypedCase | (TypedCase & { errors: ListenerError[] }) {
  const file = path.join(root, `src/case-${randomUUID()}.${extension}`);
  writeFileSync(file, code);
  return {
    filename: file,
    code,
    ...(name === undefined ? {} : { errors: [{ messageId: 'missingListener', data: { name } }] }),
  };
}

const MAILER =
  'import { ImapFlow } from "imapflow"; class Mailer extends ImapFlow {} export async function open() { const client = new Mailer(); await client.connect(); }';
const PROJECT_SOCKET =
  'import { Socket } from "node:net"; class Link extends Socket {} export function open(port: number) { const link = new Link(); link.connect(port); }';

tester.run('require-error-listener with types', rule, {
  valid: [
    typed(
      'import { createReadStream } from "node:fs"; import { drain } from "./guards"; export async function read(path: string) { const stream = createReadStream(path); await drain(stream); }',
    ),
    typed(
      'import { createReadStream } from "node:fs"; import { relay } from "./guards"; export function read(path: string) { const stream = createReadStream(path); relay(stream); }',
    ),
    typed(
      'import { createReadStream } from "node:fs"; import { Watcher } from "./guards"; export function read(path: string) { const stream = createReadStream(path); return new Watcher(stream).start(); }',
    ),
    typed(
      'declare const Client: any; export function start() { const client = new Client(); client.run(); }',
    ),
    typed(
      'import { createReadStream } from "node:fs"; import { guard } from "./guards"; export function read(path: string) { const stream = createReadStream(path); guard(stream); stream.resume(); }',
    ),
    typed(
      'import { createReadStream, createWriteStream } from "node:fs"; import { copy } from "./guards"; export async function run(a: string, b: string) { const input = createReadStream(a); await copy(input, createWriteStream(b).on("error", () => {})); }',
    ),
    typed(
      'import { createReadStream } from "node:fs"; export class Files { read(path: string) { const stream = createReadStream(path); this.watch(stream); stream.resume(); } private watch(stream: NodeJS.EventEmitter) { stream.on("error", () => {}); } }',
    ),
    typed(
      'import { createReadStream } from "node:fs"; import type { Reply } from "fastify"; export function send(reply: Reply, path: string) { const stream = createReadStream(path); reply.send(stream); }',
    ),
    typed(
      'import { Bus } from "bus"; export function start() { const bus = new Bus(); bus.emit("ready"); }',
    ),
    typed(
      'import { EventEmitter } from "node:events"; export function start() { const events = new EventEmitter(); events.emit("ready"); }',
    ),
    typed(
      'import { EventEmitter } from "node:events"; class Hub extends EventEmitter {} export function start() { const hub = new Hub(); hub.emit("ready"); }',
    ),
    typed(
      'import { ImapFlow } from "imapflow"; class Mailer extends ImapFlow {} export async function open() { const client = new Mailer(); client.on("error", () => {}); await client.connect(); }',
    ),
    typed(
      'import { Readable } from "node:stream"; class Lines extends Readable {} export function read(out) { const lines = new Lines(); lines.pipe(out); }',
      undefined,
      'js',
    ),
  ],
  invalid: [
    typed(
      'import { createReadStream } from "node:fs"; declare const opaque: any; export function read(path: string) { const stream = createReadStream(path); opaque(stream); }',
      'stream',
    ),
    typed(
      'import { createReadStream } from "node:fs"; declare function hidden(value: object): void; export function read(path: string) { const stream = createReadStream(path); hidden(stream); }',
      'stream',
    ),
    typed(
      'import { createReadStream } from "node:fs"; import { each } from "./guards"; export function read(path: string) { const stream = createReadStream(path); each(stream); }',
      'stream',
    ),
    typed(
      'import { createReadStream } from "node:fs"; import { inert } from "./guards"; export function read(path: string) { const stream = createReadStream(path); inert(stream, []); }',
      'stream',
    ),
    typed(MAILER, 'client'),
    typed(PROJECT_SOCKET, 'link'),
    typed(
      'import { createReadStream } from "node:fs"; function watch(stream: NodeJS.EventEmitter) { stream.on("data", () => {}); } export function read(path: string) { const stream = createReadStream(path); watch(stream); }',
      'stream',
    ),
    typed(
      'import { createReadStream } from "node:fs"; import { ignore } from "./guards"; export function read(path: string) { const stream = createReadStream(path); ignore(stream); }',
      'stream',
    ),
    typed(
      'import { createReadStream } from "node:fs"; export function read(path: string, out: NodeJS.WritableStream) { const stream = createReadStream(path); stream.pipe(out); }',
      'stream',
    ),
    typed(
      'import { spawn } from "node:child_process"; export function run() { const child = spawn("ls"); child.on("exit", () => {}); }',
      'child',
      'js',
    ),
  ],
});
