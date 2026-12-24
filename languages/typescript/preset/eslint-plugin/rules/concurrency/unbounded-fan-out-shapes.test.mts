import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './unbounded-fan-out.mts';

const tester = typescriptRuleTester();

const perUrl = (body: string, prelude = '') =>
  `${prelude} await Promise.all(urls.map((url) => ${body}));`;
const typedParameter = (imports: string, type: string, call = 'api.get(id)') =>
  `${imports} export function all(api: ${type}, ids: string[]) { return Promise.all(ids.map((id) => ${call})); }`;
const injected = (token: string, prelude = 'import { inject } from "@angular/core";') =>
  `${prelude} import { HttpClient } from "@angular/common/http"; const http = inject(${token}); ${perUrl('http.get(url)')}`;

function reported(code: string, operation: string, more: Record<string, string> = {}) {
  const data = { combinator: 'Promise.all', via: '', target: 'remote service', operation };
  return {
    code,
    errors: [{ messageId: 'unbounded', data: { ...data, collection: 'urls', ...more } }],
  };
}

tester.run('unbounded-fan-out clients', rule, {
  valid: [
    perUrl('a.get(url)', 'const a = makeFactory()();'),
    perUrl('create(url)', 'import { create } from "axios";'),
    perUrl('(() => url)()'),
    perUrl('(function () { return url; })()'),
    perUrl(
      'producer.send(url)',
      'import { Kafka } from "kafkajs"; const producer = new Kafka({})[name]();',
    ),
    perUrl('a.get(url)', 'const [a] = require("axios");'),
    perUrl('rest.get(url)', 'const { ...rest } = require("axios");'),
    perUrl('g(url)', 'const { get: [g] } = require("axios");'),
    perUrl('g.get(url)', 'const { default: { g } } = require("axios");'),
    injected('HttpClient', 'function inject(token) { return token; }'),
    injected('"token"'),
    injected('OtherToken'),
    injected('HttpClient', 'import { inject } from "./di";'),
    typedParameter('import type { AxiosInstance } from "axios";', 'readonly AxiosInstance[]'),
    typedParameter(
      'import type { GetObjectCommand } from "@aws-sdk/client-s3";',
      'GetObjectCommand',
      'api.send(id)',
    ),
    perUrl(
      'h.get(url)',
      'const a = make(); const b = a; const c = b; const d = c; const e = d; const f = e; const g = f; const h = g;',
    ),
    'await Promise.all(buildTasks());',
    'await Promise.all(urls[method]((url) => fetch(url)));',
    'await Promise.all(factory.from(urls, (url) => fetch(url)));',
    'await Promise.all();',
    'const tasks = []; for (;;) { tasks.push(fetch(next())); } await Promise.all(tasks);',
    'await Promise.all([...[...[...[...[...[...[1]]]]]]]);',
    'const tasks = []; for (const url of urls) { function add() { tasks.push(fetch(url)); } } await Promise.all(tasks);',
    'const tasks = []; for (const url of urls) { const add = tasks.push; } await Promise.all(tasks);',
    'import pMap from "p-map"; await pMap(urls);',
    perUrl(
      'a(url)',
      'const a = async (x) => b(x); const b = async (x) => c(x); const c = async (x) => d(x); const d = async (x) => e(x); const e = async (x) => x;',
    ),
  ],
  invalid: [
    reported(perUrl('send(url)', 'const { request: send } = require("undici");'), 'send()'),
    reported(
      perUrl(
        'client.send(url)',
        'import { S3Client } from "@aws-sdk/client-s3"; declare const client: S3Client;',
      ),
      'client.send()',
    ),
    reported(
      typedParameter('import type * as http from "axios";', 'http.AxiosInstance'),
      'api.get()',
      {
        collection: 'ids',
      },
    ),
    reported(perUrl('sema[0 + 1](url).then(() => fetch(url))'), 'fetch()'),
    reported(
      perUrl(
        'a.averyveryveryveryveryveryverylongpropertyname.client.send(url)',
        'import OpenAI from "openai"; const a = new OpenAI();',
      ),
      'a call',
    ),
    reported(
      perUrl(
        'mid(url)',
        'async function leaf(x) { return fetch(x); } async function mid(x) { return leaf(x); }',
      ),
      'mid()',
      {
        via: ' (which calls `fetch()`)',
      },
    ),
    reported(
      perUrl(
        'emit(url)',
        'import Redis from "ioredis"; const redis = new Redis(); async function emit(x) { return redis.publish("e", x); }',
      ),
      'emit()',
      {
        via: ' (which publishes through `redis.publish()`)',
        target: 'broker',
      },
    ),
    reported(
      'await Promise.all(service.accounts.filtered.byRegion.andSomeOtherVeryLongName.map((url) => fetch(url)));',
      'fetch()',
      { collection: 'the collection' },
    ),
    reported(
      'await Promise.all(urls.map((url) => fetch(url))); export const n = counts[0 + 1];',
      'fetch()',
    ),
  ],
});

const LIMITED: readonly (readonly [string, string])[] = [
  ['import pThrottle from "p-throttle";', 'pThrottle({ limit: 2, interval: 1000 })'],
  ['import { Mutex } from "async-mutex";', 'new Mutex()'],
  ['import { Semaphore } from "async-mutex";', 'new Semaphore(4)'],
  ['import { RateLimiter } from "limiter";', 'new RateLimiter({ tokensPerInterval: 5 })'],
];

typescriptRuleTester().run('unbounded-fan-out: libraries that limit the calls', rule, {
  valid: LIMITED.map(([header, limiter]) =>
    perUrl('gate.runExclusive(() => fetch(url))', `${header} const gate = ${limiter};`),
  ),
  invalid: [
    reported(
      perUrl(
        'gate.runExclusive(() => fetch(url))',
        'import { RateLimiter } from "limiter"; const gate = new RateLimiter();',
      ),
      'fetch()',
    ),
  ],
});

typescriptRuleTester().run('unbounded-fan-out: a mapper that is a member of an object', rule, {
  valid: ['import pMap from "p-map"; await tools.pMap(urls, (url) => fetch(url));'],
  invalid: [],
});

typescriptRuleTester().run('unbounded-fan-out: a client given as a default value', rule, {
  valid: [],
  invalid: [
    reported(
      'import axios, { type AxiosInstance } from "axios"; export function all(ids: string[], api: AxiosInstance = axios.create()) { return Promise.all(ids.map((id) => api.get(id))); }',
      'api.get()',
      { collection: 'ids' },
    ),
  ],
});

typescriptRuleTester().run('unbounded-fan-out with Promise not declared as a global', rule, {
  valid: [],
  invalid: [
    {
      ...reported(perUrl('fetch(url)'), 'fetch()'),
      languageOptions: { globals: { Promise: 'off' } },
    },
  ],
});
