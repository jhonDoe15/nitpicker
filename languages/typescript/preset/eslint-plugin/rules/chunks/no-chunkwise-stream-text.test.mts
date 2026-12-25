import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { typedIoProject } from '../../test-support/projects/typed-io-project.mts';
import { rule } from './no-chunkwise-stream-text.mts';

const STORE = [
  'export interface Buffer extends Uint8Array { toString(encoding?: string): string; includes(value: string): boolean }',
  'export declare const Buffer: { concat(parts: Buffer[]): Buffer };',
  'export interface Readable { on(event: "data", listener: (chunk: any) => void): this; on(event: "end", listener: () => void): this; setEncoding(encoding: string): this; [Symbol.asyncIterator](): AsyncIterableIterator<any> }',
  'export interface Socket { on(event: "data", listener: (chunk: Buffer) => void): this; on(event: "end", listener: () => void): this }',
  'export declare const child: { stdout: Readable; stderr: Readable };',
  'export declare const socket: Socket;',
  'export declare const frames: AsyncIterable<Uint8Array>;',
  'export declare const messages: AsyncIterable<string>;',
  'export declare const READY: string;',
  'export declare const Readable: { from(items: unknown): Readable };',
  'export declare const fs: { createReadStream(path: string, encoding?: string): Readable };',
].join('\n');

const { tester, typed } = typedIoProject('chunk-text', STORE);
const HEADER =
  "import { Buffer, child, socket, frames, messages, READY, Readable, fs } from './store';\n";

function body(code: string) {
  return typed(`${HEADER}${code}`);
}

const kinds = (messageId: 'collected' | 'decoded' | 'matched') => ({ messageId });

type Invalid = { readonly code: string; readonly id: 'collected' | 'decoded' | 'matched' };

const INVALID: readonly Invalid[] = [
  {
    code: 'const state = { out: "" }; child.stdout.on("data", (chunk) => { state.out += chunk; });',
    id: 'collected',
  },
  {
    code: 'let out = ""; socket.on("data", (chunk: Buffer | string) => { out += chunk; });',
    id: 'collected',
  },
  {
    code: 'let out = ""; child.stdout.on("data", (chunk) => { out += chunk; });',
    id: 'collected',
  },
  {
    code: 'let out = ""; child.stdout.on("data", (chunk) => { out += chunk.toString(); });',
    id: 'collected',
  },
  {
    code: 'let out = ""; child.stderr.on("data", (chunk) => { out += String(chunk); });',
    id: 'collected',
  },
  {
    code: 'let out = ""; socket.on("data", (chunk) => { out += chunk.toString("utf8"); });',
    id: 'collected',
  },
  {
    code: 'let out = ""; (async () => { for await (const chunk of child.stdout) { out += chunk; } })();',
    id: 'collected',
  },
  {
    code: 'const decoder = new TextDecoder(); const lines: string[] = []; (async () => { for await (const frame of frames) lines.push(decoder.decode(frame)); })();',
    id: 'decoded',
  },
  {
    code: 'const decoder = new TextDecoder(); socket.on("data", (chunk) => { decoder.decode(chunk); });',
    id: 'decoded',
  },
  {
    code: 'child.stdout.on("data", (chunk) => { if (String(chunk).includes(READY)) done(); });',
    id: 'matched',
  },
  {
    code: 'child.stdout.on("data", (chunk) => { if (chunk.toString().indexOf(READY) >= 0) done(); });',
    id: 'matched',
  },
  {
    code: 'socket.on("data", (chunk) => { if (chunk.includes(READY)) done(); });',
    id: 'matched',
  },
  {
    code: 'child.stdout.on("data", (chunk) => { if (/ready/.test(chunk.toString())) done(); });',
    id: 'matched',
  },
  {
    code: 'socket.on("data", (data: Buffer) => { const str = data.toString(); if (str.indexOf(READY) !== -1) done(); });',
    id: 'matched',
  },
];

tester.run('no-chunkwise-stream-text', rule, {
  valid: [
    'const parts: Buffer[] = []; child.stdout.on("data", (chunk: Buffer) => { parts.push(chunk); }); child.stdout.on("end", () => { Buffer.concat(parts).toString("utf8"); });',
    'let out = ""; child.stdout.setEncoding("utf8"); child.stdout.on("data", (chunk) => { out += chunk; });',
    'let out = ""; child.stdout.setEncoding("utf8"); child.stdout.on("data", (chunk) => { if (chunk.includes(READY)) out = "x"; });',
    'let out = ""; const encoding = "utf8"; child.stdout.on("data", (chunk) => { out += chunk; });',
    'let out = ""; other.on("data", (chunk) => { out += chunk; });',
    'let out = ""; child.stdout.on("close", (chunk) => { out += chunk; });',
    'child.stdout.on("data", (chunk) => { let local = ""; local += chunk; });',
    'let out = ""; child.stdout.on("data", (chunk: Buffer) => { out += chunk.toString("hex"); });',
    'const decoder = new TextDecoder(); const lines: string[] = []; (async () => { for await (const frame of frames) lines.push(decoder.decode(frame, { stream: true })); })();',
    'const decoder = new TextDecoder(); socket.on("data", (chunk) => { decoder.decode(chunk, { stream: true }); });',
    'let out = ""; (async () => { for await (const message of messages) { out += message; } })();',
    'let out = ""; child.stdout.on("data", (chunk) => { out += "x"; if (out.includes(READY)) out = ""; });',
    'socket.on("data", (chunk) => { const view = chunk.length; });',
    'socket.on("data", (data: Buffer) => { const str = data.toString(); log(str); });',
    'let out = ""; (async () => { for await (const chunk of Readable.from(["a"])) { out += chunk; } })();',
    'const source = Readable.from(["a"]); let out = ""; source.on("data", (chunk) => { out += chunk; });',
    'let out = ""; (async () => { for await (const chunk of fs.createReadStream("x", "utf8")) { out += chunk; } })();',
    'const holder: { frame?: Uint8Array } = {}; (async () => { for await (holder.frame of frames) log(holder.frame); })();',
    'let out = ""; for (const part of ["a", "b"]) { out += part; }',
    'let last = ""; child.stdout.on("data", (chunk) => { last = chunk; });',
    'declare const collect: (chunk: Buffer) => void; child.stdout.on("data", collect);',
    'child.stdout.on("data", () => { done(); });',
  ].map(body),
  invalid: INVALID.map(({ code, id }) => ({ ...body(code), errors: [kinds(id)] })),
});

typescriptRuleTester().run('no-chunkwise-stream-text without types', rule, {
  valid: ['let out = ""; child.stdout.on("data", (chunk) => { out += chunk; });'],
  invalid: [],
});

const inAsync = (code: string) => `let out = ""; let chunk; (async () => { ${code} })();`;
const onData = (append: string, declared = 'let out = "";') =>
  `${declared} child.stdout.on("data", (chunk) => { ${append} });`;

tester.run('no-chunkwise-stream-text: loop variables declared outside the loop', rule, {
  valid: [
    inAsync('for await (chunk of messages) { out += chunk; }'),
    inAsync('const stream = messages; for await (chunk of stream) { out += chunk; }'),
    inAsync('for await (chunk of child.stdout) { chunk = text(chunk); out += chunk; }'),
    inAsync('for await (chunk of child.stdout) { done(); } out += chunk;'),
    inAsync('for await (missing of child.stdout) { out += missing; }'),
    inAsync('for await (const [] of child.stdout) { out += chunk; }'),
    inAsync('for (chunk of [READY]) { out += chunk; }'),
  ].map(body),
  invalid: [
    inAsync('for await (chunk of child.stdout) { out += chunk; }'),
    inAsync('const { stdout } = child as any; for await (chunk of stdout) { out += chunk; }'),
    inAsync('for await (chunk of child.stdout) { out += chunk; } out += chunk;'),
    'let out = ""; let chunk: Buffer; (async () => { for await (chunk of socket as any) { out += chunk; } })();',
  ].map((code) => ({ ...body(code), errors: [kinds('collected')] })),
});

tester.run('no-chunkwise-stream-text: named handlers and other ways to append', rule, {
  valid: [
    'let out = ""; child.stdout.on("data", function collect() { out += collect; });',
    onData('missing += chunk;'),
    onData('out = chunk + out;'),
    onData('out = other + chunk;'),
    onData('out = out - chunk;'),
    onData('out -= chunk;'),
    onData('[out] = [out] + chunk;'),
    onData('out += out + chunk;'),
    onData('const next = out + chunk; done(next);'),
    onData('let local = ""; local = local + chunk;'),
  ].map(body),
  invalid: [
    'let out = ""; child.stdout.on("data", function collect(chunk) { out += chunk; });',
    onData('out! += chunk;', 'let out: string | undefined = "";'),
    onData('(out as string) += chunk;', 'let out: unknown = "";'),
    onData('out = out + chunk;'),
    onData('out = out + chunk.toString();'),
    onData('out = out! + chunk;', 'let out: string | undefined = "";'),
    onData('state.out = state.out + chunk;', 'const state = { out: "" };'),
  ].map((code) => ({ ...body(code), errors: [kinds('collected')] })),
});

const onText = (use: string) =>
  `child.stdout.on("data", (chunk) => { const text = chunk.toString(); ${use}; });`;
const onBytes = (use: string) => `socket.on("data", (chunk) => { ${use}; });`;

const ONE_BYTE = [
  ...[
    'chunk.includes(10)',
    'chunk.indexOf(0x0a)',
    'chunk.indexOf(0xff, 4)',
    "chunk.includes('\\n')",
    "chunk.indexOf('\\n', 0, 'utf8')",
    'chunk.includes(`;`)',
    "const NEWLINE = '\\n'; chunk.includes(NEWLINE)",
    'const NEWLINE = 10; chunk.indexOf(NEWLINE)',
  ].map(onBytes),
  ...[
    "text.indexOf('\\n')",
    "text.includes('\\0')",
    "text.startsWith('{')",
    "text.endsWith('\\n')",
  ].map(onText),
];

const SPLITTABLE = [
  ...[
    "chunk.includes('\\r\\n')",
    "chunk.includes('é')",
    "chunk.indexOf('\\n', 0, 'utf16le')",
    'chunk.includes(READY)',
  ].map(onBytes),
  ...[
    "text.startsWith('OK')",
    "text.endsWith('\\r\\n')",
    'text.indexOf(10)',
    "text.match('.')",
    "text.search('\\n')",
    '/\\n/.test(text)',
    "text.includes('')",
  ].map(onText),
];

tester.run('no-chunkwise-stream-text: a separator of one byte cannot be split', rule, {
  valid: ONE_BYTE.map(body),
  invalid: SPLITTABLE.map((code) => ({ ...body(code), errors: [kinds('matched')] })),
});
