import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';

const tester = typescriptRuleTester();
const missing = (call: string) => [{ messageId: 'noTimeout', data: { call } }];

const options = [{ fetch: 'server-code' }];

tester.runWithoutFixes(
  'require-http-timeout in a browser project checks fetch in server code only',
  {
    valid: [
      {
        name: 'a component',
        filename: 'src/shop.tsx',
        options,
        code: [
          'import { useEffect } from "react";',
          'export function Shop({ url }) {',
          '  useEffect(() => {',
          '    void fetch(url);',
          '  }, [url]);',
          '  return null;',
          '}',
        ].join('\n'),
      },
      {
        name: 'nothing in the file says where it runs',
        filename: 'src/shop.ts',
        options,
        code: ['export async function load(url) {', '  return fetch(url);', '}'].join('\n'),
      },
      {
        name: 'a module that bundlers replace for the browser',
        filename: 'src/shop.ts',
        options,
        code: [
          'import { join } from "node:path";',
          'export const load = (base, name) => fetch(join(base, name));',
        ].join('\n'),
      },
      {
        name: 'only a type of a server framework',
        filename: 'src/shop.ts',
        options,
        code: [
          'import type { Request } from "express";',
          'export const load = (request: Request, url) => fetch(url);',
        ].join('\n'),
      },
      {
        name: 'a file marked for the browser',
        filename: 'src/shop.ts',
        options,
        code: [
          '"use client";',
          'import { readFile } from "node:fs/promises";',
          'export const load = (url) => fetch(url);',
        ].join('\n'),
      },
      {
        name: 'a server call with a limit',
        filename: 'src/shop.ts',
        options,
        code: [
          'import express from "express";',
          'export const app = express();',
          'app.get("/shop", async (_request, response) => {',
          '  const answer = await fetch("https://shop.test", { signal: AbortSignal.timeout(5000) });',
          '  response.sendStatus(answer.status);',
          '});',
        ].join('\n'),
      },
      {
        name: 'a route folder outside of the app folder',
        filename: 'src/features/orders/route.ts',
        options,
        code: 'export const load = (url) => fetch(url);',
      },
    ],
    invalid: [
      {
        name: 'a server framework',
        filename: 'src/shop.ts',
        options,
        code: [
          'import express from "express";',
          'export const app = express();',
          'app.get("/shop", async (_request, response) => {',
          '  const answer = await fetch("https://shop.test");',
          '  response.sendStatus(answer.status);',
          '});',
        ].join('\n'),
        errors: missing('fetch()'),
      },
      {
        name: 'a module that only Node has',
        filename: 'src/shop.ts',
        options,
        code: [
          'import { writeFile } from "node:fs/promises";',
          'export async function save(url, file) {',
          '  const answer = await fetch(url);',
          '  await writeFile(file, await answer.text());',
          '}',
        ].join('\n'),
        errors: missing('fetch()'),
      },
      {
        name: 'a module that only Node has, by its old name',
        filename: 'src/shop.ts',
        options,
        code: [
          'import { spawn } from "child_process";',
          'export const start = async (url) => {',
          '  await fetch(url);',
          '  spawn("sync");',
          '};',
        ].join('\n'),
        errors: missing('fetch()'),
      },
      {
        name: 'a file kept out of the browser',
        filename: 'src/shop.ts',
        options,
        code: [
          'import "server-only";',
          'export async function load(url) {',
          '  return fetch(url);',
          '}',
        ].join('\n'),
        errors: missing('fetch()'),
      },
      {
        name: 'server actions',
        filename: 'src/shop.ts',
        options,
        code: [
          '"use server";',
          'export async function load(url) {',
          '  return fetch(url);',
          '}',
        ].join('\n'),
        errors: missing('fetch()'),
      },
      {
        name: 'a route of the app folder',
        filename: 'app/api/orders/route.ts',
        options,
        code: [
          'export async function GET() {',
          '  return fetch("https://shop.test/orders", { next: { revalidate: 60 } });',
          '}',
        ].join('\n'),
        errors: missing('fetch()'),
      },
      {
        name: 'a route of the pages folder',
        filename: 'src/pages/api/orders.ts',
        options,
        code: [
          'export default async function handler(_request, response) {',
          '  const answer = await fetch("https://shop.test/orders");',
          '  response.status(answer.status).end();',
          '}',
        ].join('\n'),
        errors: missing('fetch()'),
      },
    ],
  },
);
