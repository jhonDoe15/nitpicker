import { cases, typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-self-recursion.mts';

function recursive(code: string, name: string) {
  return { code, errors: [{ messageId: 'recursion' as const, data: { name } }] };
}

typescriptRuleTester().run('no-self-recursion callees', rule, {
  valid: cases([
    'function walk(xs) { return handlers[kind()](walk); }',
    'function poll() { return emitter.on("done", () => poll()); }',
  ]),
  invalid: [
    recursive('function walk() { return makeRunner()(() => walk()); }', 'walk'),
    recursive('function load() { return api.then(() => load()); }', 'load'),
    recursive('const spin = () => { spin(); };', 'spin'),
    recursive('export default function again() { again(); }', 'again'),
    {
      code: 'function ping() { pong(); }\nfunction pong() { ping(); }',
      errors: [{ messageId: 'mutualRecursion' as const, data: { name: 'ping', other: 'pong' } }],
    },
  ],
});
