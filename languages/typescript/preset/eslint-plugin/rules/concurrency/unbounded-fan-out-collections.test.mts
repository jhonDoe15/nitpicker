import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './unbounded-fan-out.mts';

const tester = typescriptRuleTester();

const all = (collection: string, prelude = '') =>
  `${prelude} await Promise.all(${collection}.map((item) => fetch(item)));`;

const flagged = (code: string) => ({ code, errors: [{ messageId: 'unbounded' }] });

tester.run('unbounded-fan-out collection sizes', rule, {
  valid: [
    all('urls.slice(-5)'),
    all('urls.slice(-(2 * 4))'),
    all('Array.from({ ...options, length: 3 })'),
    all('urls.slice(0, sizes[i + 1])'),
    'await Promise.all(Array.from({ length: urls.length }));',
    'for (const part of _.chunk(urls, 20)) { await Promise.all(part.map((item) => fetch(item))); }',
  ],
  invalid: [
    all('urls.slice(-count)'),
    all('urls.slice(-"5")'),
    all('urls.slice(count)'),
    all('_.chunk(urls, 20)'),
    all('urls.slice(-(-(-(-(-(-(-(-count))))))))'),
    all('Array.from({ size: 3 })'),
    all('Array.from({ length: urls.length })'),
    all('loaders[kind]()'),
    all('makeLoader()()'),
    all('urls.sort().sort().sort().sort().sort().sort().sort()'),
    all('pending', 'const pending = []; for (const url of urls) { pending.push(url); }'),
    'for (const part of makeChunker()(urls, 20)) { await Promise.all(part.map((item) => fetch(item))); }',
  ].map(flagged),
});
