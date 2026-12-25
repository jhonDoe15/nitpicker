import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { typedTsProject } from '../../../test-support/projects/typed-ts-project.mts';
import { rule } from '../unbounded-fan-out.mts';

const FILES = {
  'send-mail.ts': [
    'export async function sendMail(address: string): Promise<void> {',
    '  await fetch("https://mail.test/send", { method: "POST", body: address, signal: AbortSignal.timeout(5000) });',
    '}',
  ].join('\n'),
  'mail.ts': 'export { sendMail as deliver } from "./send-mail";',
  'geo-client.ts': [
    'export class GeoClient {',
    '  async locate(address: string): Promise<string> {',
    '    const answer = await fetch(`https://geo.test/${address}`, { signal: AbortSignal.timeout(5000) });',
    '    return answer.text();',
    '  }',
    '}',
  ].join('\n'),
  'polite-mail.ts': [
    'import pLimit from "p-limit";',
    '',
    'const limit = pLimit(8);',
    '',
    'export async function sendPolitely(address: string): Promise<void> {',
    '  await limit(() => fetch("https://mail.test/send", { method: "POST", body: address, signal: AbortSignal.timeout(5000) }));',
    '}',
  ].join('\n'),
  'format.ts': [
    'export async function format(address: string): Promise<string> {',
    '  return address.trim().toLowerCase();',
    '}',
  ].join('\n'),
  'types.ts': ['export interface Mailer {', '  send(address: string): Promise<void>;', '}'].join(
    '\n',
  ),
};
const LIMITER = [
  'export type LimitFunction = <T>(work: () => Promise<T>) => Promise<T>;',
  'export default function pLimit(concurrency: number): LimitFunction;',
].join('\n');

const { tester, write } = typedTsProject('nitpicker-fan-out-files-', {
  lib: ['ES2022', 'DOM'],
  prepare: (root) => {
    const library = path.join(root, 'node_modules/p-limit');
    mkdirSync(library, { recursive: true });
    writeFileSync(path.join(library, 'package.json'), '{"name":"p-limit","types":"index.d.ts"}');
    writeFileSync(path.join(library, 'index.d.ts'), LIMITER);
    for (const [name, text] of Object.entries(FILES)) {
      writeFileSync(path.join(root, 'src', name), text);
    }
  },
});

function silent(name: string, lines: string[]) {
  const code = lines.join('\n');
  return { name, filename: write(code, 'ts'), code };
}

function reported(name: string, [operation, via]: [string, string], lines: string[]) {
  const data = {
    combinator: 'Promise.all',
    operation,
    via: ` (which calls \`${via}\`)`,
    collection: 'addresses',
    target: 'remote service',
  };
  return { ...silent(name, lines), errors: [{ messageId: 'unbounded', data }] };
}

tester.run('unbounded-fan-out through a helper in another file', rule, {
  valid: [
    silent('limited in the helper', [
      'import { sendPolitely } from "./polite-mail";',
      '',
      'export async function newsletter(addresses: string[]): Promise<void> {',
      '  await Promise.all(addresses.map((address) => sendPolitely(address)));',
      '}',
    ]),
    silent('local helper', [
      'import { format } from "./format";',
      '',
      'export async function formatted(addresses: string[]): Promise<string[]> {',
      '  return Promise.all(addresses.map((address) => format(address)));',
      '}',
    ]),
    silent('only a type', [
      'import type { Mailer } from "./types";',
      '',
      'export async function newsletter(mailer: Mailer, addresses: string[]): Promise<void> {',
      '  await Promise.all(addresses.map((address) => mailer.send(address)));',
      '}',
    ]),
    silent('two addresses', [
      'import { sendMail } from "./send-mail";',
      '',
      'export async function both(first: string, second: string): Promise<void> {',
      '  await Promise.all([first, second].map((address) => sendMail(address)));',
      '}',
    ]),
  ],
  invalid: [
    reported(
      'imported function',
      ['sendMail()', 'fetch()'],
      [
        'import { sendMail } from "./send-mail";',
        '',
        'export async function newsletter(addresses: string[]): Promise<void> {',
        '  await Promise.all(addresses.map((address) => sendMail(address)));',
        '}',
      ],
    ),
    reported(
      'renamed export',
      ['deliver()', 'fetch()'],
      [
        'import { deliver } from "./mail";',
        '',
        'export async function newsletter(addresses: string[]): Promise<void> {',
        '  await Promise.all(addresses.map(deliver));',
        '}',
      ],
    ),
    reported(
      'injected client',
      ['this.position()', 'this.geo.locate()'],
      [
        'import type { GeoClient } from "./geo-client";',
        '',
        'export class Addresses {',
        '  constructor(private readonly geo: GeoClient) {}',
        '',
        '  private async position(address: string): Promise<string> {',
        '    return this.geo.locate(address.trim());',
        '  }',
        '',
        '  async positions(addresses: string[]): Promise<string[]> {',
        '    return Promise.all(addresses.map((address) => this.position(address)));',
        '  }',
        '}',
      ],
    ),
    reported(
      'collected in a loop',
      ['sendMail()', 'fetch()'],
      [
        'import { sendMail } from "./send-mail";',
        '',
        'export async function newsletter(addresses: string[]): Promise<void> {',
        '  const pending: Promise<void>[] = [];',
        '  for (const address of addresses) {',
        '    pending.push(sendMail(address));',
        '  }',
        '  await Promise.all(pending);',
        '}',
      ],
    ),
  ],
});
