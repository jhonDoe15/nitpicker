import {
  chainedCalls,
  httpWithoutTimeout as untypedHttpWithoutTimeout,
} from '../../../../adapters/kotlin/scan/security/clients.mts';
import { kindOfBody } from '../shared/body-kind.mts';
import { kotlinRecipe } from '../shared/kotlin-recipe.mts';
import { closingIndex, enclosingOpen, openBrackets } from '../shared/kotlin-scan.mts';
import type { KotlinEdit, KotlinFound, ScannedKotlin } from '../shared/kotlin-scan.mts';

const httpWithoutTimeout: (scanned: ScannedKotlin) => readonly { readonly offset: number }[] =
  untypedHttpWithoutTimeout;

const SECONDS = 10;
const REQUEST_BUILDER = /^HttpRequest\s*\.\s*newBuilder\s*\(/u;
const JAX_RS_BUILDER = /^ClientBuilder\s*\.\s*newBuilder\s*\(/u;
const CONNECTION_CAST = /\.\s*openConnection\s*\(\s*\)\s+as\s+(?:java\.net\.)?HttpURLConnection/u;
const CONNECTION = new RegExp(
  String.raw`^(?:val|var)\s+(\w+)\s*(?::[^=\n]*)?=[^\n]*${CONNECTION_CAST.source}[ \t]*$`,
  'u',
);
const THIS_SCOPE = /(?:(\w+)\s*\??\.\s*(?:apply|run)|\bwith\s*\(\s*(\w+)\s*\))\s*(?:\w+@\s*)?$/u;
const IT_SCOPE = /(\w+)\s*\??\.\s*(?:also|let)\s*(?:\w+@\s*)?$/u;
const MEMBER_WRITE = /\b(?<!\.\s*)(?:(\w+)\s*\??\.\s*)?(\w+)\s*(?:=(?!=)|(\())/gu;
const TIMEOUTS = ['connectTimeout', 'readTimeout'];

function beforeBuild(code: string, open: number, text: string): KotlinEdit[] {
  return chainedCalls(code, open)
    .slice(-1)
    .filter(({ name }) => name === 'build')
    .map((build) => ({ start: build.dot, end: build.dot, text: `${text}${build.gap}` }));
}

function requestEdits(code: string, open: number): KotlinEdit[] {
  return beforeBuild(code, open, `.timeout(java.time.Duration.ofSeconds(${String(SECONDS)}))`);
}

function jaxRsEdits(code: string, open: number): KotlinEdit[] {
  const unit = 'java.util.concurrent.TimeUnit.SECONDS';
  const timeouts = `.connectTimeout(${String(SECONDS)}, ${unit}).readTimeout(${String(SECONDS)}, ${unit})`;
  return beforeBuild(code, open, timeouts);
}

function blockReceiver(code: string, offset: number, scope: RegExp): string | undefined {
  const receivers = openBrackets(code, offset).flatMap((open) => {
    const match = scope.exec(code.slice(0, open));
    return match === null ? [] : [match[1] ?? match[2]];
  });
  return receivers.at(-1);
}

function setsTimeout(body: string, name: string, property: string): boolean {
  const setter = `set${property.charAt(0).toUpperCase()}${property.slice(1)}`;
  return [...body.matchAll(MEMBER_WRITE)].some(
    ({ index, 1: owner = 'this', 2: member, 3: call }) => {
      if (member !== (call === undefined ? property : setter)) {
        return false;
      }
      if (owner === 'this') {
        return blockReceiver(body, index, THIS_SCOPE) === name;
      }
      return owner === name || (owner === 'it' && blockReceiver(body, index, IT_SCOPE) === name);
    },
  );
}

function connectionEdits(code: string, offset: number): KotlinEdit[] {
  const lineEnd = code.indexOf('\n', offset);
  const end = lineEnd === -1 ? code.length : lineEnd;
  const name = CONNECTION.exec(code.slice(offset, end))?.[1];
  const open = enclosingOpen(code, offset);
  if (name === undefined || open === -1 || kindOfBody(code, open) !== 'other') {
    return [];
  }
  const before = code.slice(code.lastIndexOf('\n', offset) + 1, offset);
  const indent = before.slice(before.trimEnd().length);
  const body = code.slice(end, closingIndex(code, open));
  const missing = TIMEOUTS.filter((property) => !setsTimeout(body, name, property));
  const lines = missing.map(
    (property) =>
      `\n${indent}${name}.${property} = ${String(SECONDS * 1000).replace(/(\d)(?=(\d{3})+$)/u, '$1_')}`,
  );
  return lines.length === 0 ? [] : [{ start: end, end, text: lines.join('') }];
}

function editsAt(code: string, offset: number): KotlinEdit[] {
  const rest = code.slice(offset);
  const request = REQUEST_BUILDER.exec(rest);
  if (request !== null) {
    return requestEdits(code, offset + request[0].length - 1);
  }
  const jaxRs = JAX_RS_BUILDER.exec(rest);
  return jaxRs === null
    ? connectionEdits(code, offset)
    : jaxRsEdits(code, offset + jaxRs[0].length - 1);
}

export const kotlinHttpTimeoutRecipe = kotlinRecipe({
  id: 'kotlin-http-timeout',
  rules: [{ tool: 'kotlin-source', rule: 'HttpWithoutTimeout' }],
  safety: 'review',
  find(scanned): KotlinFound[] {
    return httpWithoutTimeout(scanned).flatMap(({ offset }) => {
      const edits = editsAt(scanned.code, offset);
      return edits.length === 0 ? [] : [{ offset, edits }];
    });
  },
});
