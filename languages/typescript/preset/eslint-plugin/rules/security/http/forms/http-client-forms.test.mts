import { withoutFixes } from '../../../../../eslint-config/rule-hints.mts';
import { ruleModule, typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule as requireHttpTimeout } from '../require-http-timeout.mts';

const tester = typescriptRuleTester();
const rule = withoutFixes(ruleModule(requireHttpTimeout));
const missing = (call: string) => [{ messageId: 'noTimeout', data: { call } }];

tester.run('require-http-timeout on an address that the code types as text or URL', rule, {
  valid: [
    {
      name: 'options typed by the caller may hold a timeout',
      code: [
        'import https, { type RequestOptions } from "node:https";',
        'export const get = (options: RequestOptions) => https.get(options, (res) => res.resume());',
      ].join('\n'),
    },
    {
      name: 'an untyped argument may be options',
      code: [
        'import https from "node:https";',
        'export const get = (target) => https.get(target, (res) => res.resume());',
      ].join('\n'),
    },
    {
      name: 'text or options may be options',
      code: [
        'import https, { type RequestOptions } from "node:https";',
        'export const get = (target: string | RequestOptions) => https.get(target, (res) => res.resume());',
      ].join('\n'),
    },
    {
      name: 'options after the address may hold a timeout',
      code: [
        'import https, { type RequestOptions } from "node:https";',
        'export const get = (url: string, options: RequestOptions) => https.get(url, options, (res) => res.resume());',
      ].join('\n'),
    },
    {
      name: 'the request is stopped after five seconds',
      code: [
        'import https from "node:https";',
        'export const get = (url: string) => {',
        '  const request = https.get(url, (res) => res.resume());',
        '  request.setTimeout(5000, () => request.destroy());',
        '  return request;',
        '};',
      ].join('\n'),
    },
  ],
  invalid: [
    {
      name: 'text',
      code: [
        'import https from "node:https";',
        'export const get = (url: string) => https.get(url, (res) => res.resume());',
      ].join('\n'),
      errors: missing('http.get()'),
    },
    {
      name: 'a URL',
      code: [
        'import https from "node:https";',
        'export const get = (url: URL) => https.get(url, (res) => res.resume());',
      ].join('\n'),
      errors: missing('http.get()'),
    },
    {
      name: 'text or a URL',
      code: [
        'import https from "node:https";',
        'export const get = (url: string | URL) => https.get(url, (res) => res.resume());',
      ].join('\n'),
      errors: missing('http.get()'),
    },
    {
      name: 'a URL made in the function',
      code: [
        'import https from "node:https";',
        'export const get = (path: string) => {',
        '  const url = new URL(path, "https://api.test");',
        '  return https.get(url, (res) => res.resume());',
        '};',
      ].join('\n'),
      errors: missing('http.get()'),
    },
    {
      name: 'text in a promise with an error listener',
      code: [
        'import https from "node:https";',
        'export const status = (url: string) =>',
        '  new Promise((resolve, reject) => {',
        '    https',
        '      .get(url, (res) => {',
        '        res.resume();',
        '        resolve(res.statusCode);',
        '      })',
        '      .on("error", reject);',
        '  });',
      ].join('\n'),
      errors: missing('http.get()'),
    },
  ],
});

tester.run('require-http-timeout on got limits that end before the answer', rule, {
  valid: [
    {
      name: 'the whole request',
      code: [
        'import got from "got";',
        'export const get = (url) => got(url, { timeout: { connect: 1000, request: 5000 } });',
      ].join('\n'),
    },
    {
      name: 'the wait for the answer',
      code: [
        'import got from "got";',
        'export const get = (url) => got(url, { timeout: { response: 5000 } });',
      ].join('\n'),
    },
    {
      name: 'one number for everything',
      code: [
        'import got from "got";',
        'export const get = (url) => got(url, { timeout: 5000 });',
      ].join('\n'),
    },
    {
      name: 'limits from the caller',
      code: [
        'import got from "got";',
        'export const get = (url, limits) => got(url, { timeout: { connect: 1000, ...limits } });',
      ].join('\n'),
    },
  ],
  invalid: [
    {
      name: 'only the connection',
      code: [
        'import got from "got";',
        'export const get = (url) => got(url, { timeout: { connect: 1000 } });',
      ].join('\n'),
      errors: missing('got()'),
    },
    {
      name: 'every step up to the sent request',
      code: [
        'import got from "got";',
        'export const get = (url) =>',
        '  got(url, { timeout: { lookup: 100, connect: 1000, secureConnect: 1000, send: 1000 } });',
      ].join('\n'),
      errors: missing('got()'),
    },
    {
      name: 'only the connection, set for a client',
      code: [
        'import got from "got";',
        'export const client = got.extend({ timeout: { connect: 1000 } });',
      ].join('\n'),
      errors: missing('got()'),
    },
  ],
});

tester.run('require-http-timeout on superagent, which waits without a limit by default', rule, {
  valid: [
    {
      name: 'a limit in the chain',
      code: [
        'import superagent from "superagent";',
        'export const get = async (url) => (await superagent.get(url).set("accept", "text/plain").timeout(5000)).text;',
      ].join('\n'),
    },
    {
      name: 'a limit for the answer',
      code: [
        'import superagent from "superagent";',
        'export const get = async (url) => (await superagent.get(url).timeout({ response: 5000 })).text;',
      ].join('\n'),
    },
    {
      name: 'a limit added in a later step',
      code: [
        'import superagent from "superagent";',
        'export const get = async (url) => {',
        '  const request = superagent.get(url);',
        '  request.timeout(5000);',
        '  return (await request).text;',
        '};',
      ].join('\n'),
    },
    {
      name: 'a request that the caller can still limit',
      code: [
        'import superagent from "superagent";',
        'export const start = (url) => superagent.get(url).set("accept", "text/plain");',
      ].join('\n'),
    },
    {
      name: 'a request that a helper can limit',
      code: [
        'import superagent from "superagent";',
        'export const get = async (url) => (await limited(superagent.get(url))).text;',
      ].join('\n'),
    },
    {
      name: 'another object of that name',
      code: 'export const get = async (superagent, url) => (await superagent.get(url)).text;',
    },
  ],
  invalid: [
    {
      name: 'an awaited request',
      code: [
        'import superagent from "superagent";',
        'export const get = async (url) => (await superagent.get(url).set("accept", "text/plain")).text;',
      ].join('\n'),
      errors: missing('superagent.get()'),
    },
    {
      name: 'a request with a body',
      code: [
        'import superagent from "superagent";',
        'export const post = async (url, body) => {',
        '  await superagent.post(url).send(body);',
        '};',
      ].join('\n'),
      errors: missing('superagent.post()'),
    },
    {
      name: 'a request in a variable',
      code: [
        'import superagent from "superagent";',
        'export const get = async (url) => {',
        '  const request = superagent.get(url);',
        '  request.set("accept", "text/plain");',
        '  return (await request).text;',
        '};',
      ].join('\n'),
      errors: missing('superagent.get()'),
    },
    {
      name: 'a request sent with end',
      code: [
        'import superagent from "superagent";',
        'export const get = (url, done) => {',
        '  superagent.get(url).end(done);',
        '};',
      ].join('\n'),
      errors: missing('superagent.get()'),
    },
    {
      name: 'a limit of zero, which means none',
      code: [
        'import superagent from "superagent";',
        'export const get = async (url) => (await superagent.get(url).timeout(0)).text;',
      ].join('\n'),
      errors: missing('superagent.get()'),
    },
  ],
});
