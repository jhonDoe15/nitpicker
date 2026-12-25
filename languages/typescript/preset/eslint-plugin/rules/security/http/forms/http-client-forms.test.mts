import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { missing, timeoutRule as rule } from './test-support/timeout-rule.mts';

function importing(line: string) {
  return (name: string, ...lines: readonly string[]) => ({
    name,
    code: [line, ...lines].join('\n'),
  });
}

const https = importing('import https from "node:https";');
const httpsWithOptions = importing('import https, { type RequestOptions } from "node:https";');
const got = importing('import got from "got";');
const superagent = importing('import superagent from "superagent";');

typescriptRuleTester().run(
  'require-http-timeout on an address that the code types as text or URL',
  rule,
  {
    valid: [
      httpsWithOptions(
        'options typed by the caller may hold a timeout',
        'export const get = (options: RequestOptions) => https.get(options, (res) => res.resume());',
      ),
      https(
        'an untyped argument may be options',
        'export const get = (target) => https.get(target, (res) => res.resume());',
      ),
      httpsWithOptions(
        'text or options may be options',
        'export const get = (target: string | RequestOptions) => https.get(target, (res) => res.resume());',
      ),
      httpsWithOptions(
        'options after the address may hold a timeout',
        'export const get = (url: string, options: RequestOptions) => https.get(url, options, (res) => res.resume());',
      ),
      https(
        'the request is stopped after five seconds',
        'export const get = (url: string) => {',
        '  const request = https.get(url, (res) => res.resume());',
        '  request.setTimeout(5000, () => request.destroy());',
        '  return request;',
        '};',
      ),
    ],
    invalid: [
      {
        ...https(
          'text',
          'export const get = (url: string) => https.get(url, (res) => res.resume());',
        ),
        errors: missing('http.get()'),
      },
      {
        ...https(
          'a URL',
          'export const get = (url: URL) => https.get(url, (res) => res.resume());',
        ),
        errors: missing('http.get()'),
      },
      {
        ...https(
          'text or a URL',
          'export const get = (url: string | URL) => https.get(url, (res) => res.resume());',
        ),
        errors: missing('http.get()'),
      },
      {
        ...https(
          'a URL made in the function',
          'export const get = (path: string) => {',
          '  const url = new URL(path, "https://api.test");',
          '  return https.get(url, (res) => res.resume());',
          '};',
        ),
        errors: missing('http.get()'),
      },
      {
        ...https(
          'text in a promise with an error listener',
          'export const status = (url: string) =>',
          '  new Promise((resolve, reject) => {',
          '    https',
          '      .get(url, (res) => {',
          '        res.resume();',
          '        resolve(res.statusCode);',
          '      })',
          '      .on("error", reject);',
          '  });',
        ),
        errors: missing('http.get()'),
      },
    ],
  },
);

typescriptRuleTester().run('require-http-timeout on got limits that end before the answer', rule, {
  valid: [
    got(
      'the whole request',
      'export const get = (url) => got(url, { timeout: { connect: 1000, request: 5000 } });',
    ),
    got(
      'the wait for the answer',
      'export const get = (url) => got(url, { timeout: { response: 5000 } });',
    ),
    got('one number for everything', 'export const get = (url) => got(url, { timeout: 5000 });'),
    got(
      'limits from the caller',
      'export const get = (url, limits) => got(url, { timeout: { connect: 1000, ...limits } });',
    ),
  ],
  invalid: [
    {
      ...got(
        'only the connection',
        'export const get = (url) => got(url, { timeout: { connect: 1000 } });',
      ),
      errors: missing('got()'),
    },
    {
      ...got(
        'every step up to the sent request',
        'export const get = (url) =>',
        '  got(url, { timeout: { lookup: 100, connect: 1000, secureConnect: 1000, send: 1000 } });',
      ),
      errors: missing('got()'),
    },
    {
      ...got(
        'only the connection, set for a client',
        'export const client = got.extend({ timeout: { connect: 1000 } });',
      ),
      errors: missing('got()'),
    },
  ],
});

typescriptRuleTester().run(
  'require-http-timeout on superagent, which waits without a limit by default',
  rule,
  {
    valid: [
      superagent(
        'a limit in the chain',
        'export const get = async (url) => (await superagent.get(url).set("accept", "text/plain").timeout(5000)).text;',
      ),
      superagent(
        'a limit for the answer',
        'export const get = async (url) => (await superagent.get(url).timeout({ response: 5000 })).text;',
      ),
      superagent(
        'a limit added in a later step',
        'export const get = async (url) => {',
        '  const request = superagent.get(url);',
        '  request.timeout(5000);',
        '  return (await request).text;',
        '};',
      ),
      superagent(
        'a request that the caller can still limit',
        'export const start = (url) => superagent.get(url).set("accept", "text/plain");',
      ),
      superagent(
        'a request that a helper can limit',
        'export const get = async (url) => (await limited(superagent.get(url))).text;',
      ),
      {
        name: 'another object of that name',
        code: 'export const get = async (superagent, url) => (await superagent.get(url)).text;',
      },
    ],
    invalid: [
      {
        ...superagent(
          'an awaited request',
          'export const get = async (url) => (await superagent.get(url).set("accept", "text/plain")).text;',
        ),
        errors: missing('superagent.get()'),
      },
      {
        ...superagent(
          'a request with a body',
          'export const post = async (url, body) => {',
          '  await superagent.post(url).send(body);',
          '};',
        ),
        errors: missing('superagent.post()'),
      },
      {
        ...superagent(
          'a request in a variable',
          'export const get = async (url) => {',
          '  const request = superagent.get(url);',
          '  request.set("accept", "text/plain");',
          '  return (await request).text;',
          '};',
        ),
        errors: missing('superagent.get()'),
      },
      {
        ...superagent(
          'a request sent with end',
          'export const get = (url, done) => {',
          '  superagent.get(url).end(done);',
          '};',
        ),
        errors: missing('superagent.get()'),
      },
      {
        ...superagent(
          'a limit of zero, which means none',
          'export const get = async (url) => (await superagent.get(url).timeout(0)).text;',
        ),
        errors: missing('superagent.get()'),
      },
    ],
  },
);
