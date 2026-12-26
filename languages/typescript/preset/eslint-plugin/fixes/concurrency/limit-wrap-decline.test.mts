import { rule } from '../../rules/concurrency/unbounded-fan-out.mts';
import { dependencyProjects, kept } from './test-support/typed-project.mts';

const IMPORT = "import pLimit from 'p-limit';\n";
const { esm, missing, devOnly, commonjs, oldCommonjs } = dependencyProjects('p-limit', {
  esm: '^6.0.0',
  commonjs: '^4.0.0',
  oldCommonjs: '^3.1.0',
});

const CALL =
  'export async function d(us: string[]) { return Promise.allSettled(us.map((u) => fetch(u))); }';

esm.tester.run('unbounded-fan-out: limiter suggestion declines on the call shape', rule, {
  valid: [],
  invalid: [
    kept(
      esm,
      'const download = (u: string) => fetch(u);\nexport async function d(us: string[]) { return Promise.allSettled(us.map(download)); }',
    ),
    kept(
      esm,
      'export async function d(us: string[]) { return Promise.allSettled(us.map(function (u) { return fetch(u); })); }',
    ),
    kept(esm, 'export const d = (us: string[]) => Promise.allSettled(us.map((u) => fetch(u)));'),
    kept(
      esm,
      'declare const us: string[];\nexport const all = await Promise.allSettled(us.map((u) => fetch(u)));',
    ),
    kept(
      esm,
      'export class C { urls: string[] = []; all = Promise.allSettled(this.urls.map((u) => fetch(u))); }',
    ),
    kept(
      esm,
      'export async function d(us: string[]) { return Promise.allSettled(us.map((u) => /* x */ fetch(u))); }',
    ),
    kept(
      esm,
      'export async function d(us: string[], self: object) { return Promise.allSettled(us.map((u) => fetch(u), self)); }',
    ),
    kept(
      esm,
      'export async function d(us: string[]) { return Promise.allSettled([...us.map((u) => fetch(u))]); }',
    ),
    kept(
      esm,
      'declare function timeout(ms: number): Promise<never>;\nexport async function d(us: string[]) { return Promise.race([Promise.allSettled(us.map((u) => fetch(u))), timeout(5000)]); }',
    ),
    kept(
      esm,
      'declare function withTimeout<T>(work: Promise<T>, ms: number): Promise<T>;\nexport async function d(us: string[]) { return withTimeout(Promise.allSettled(us.map((u) => fetch(u))), 5000); }',
    ),
    kept(
      esm,
      'const pLimit = 1;\nexport async function d(us: string[]) { return Promise.allSettled(us.map((u) => fetch(u))) && pLimit; }',
    ),
    kept(
      esm,
      'import pLimit from "other";\nexport async function d(us: string[]) { return Promise.allSettled(us.map((u) => fetch(u))) && pLimit; }',
    ),
    kept(
      esm,
      `${IMPORT}export async function d(us: string[]) { const pLimit = 2; return Promise.allSettled(us.map((u) => fetch(u))) && pLimit; }`,
    ),
  ],
});

missing.tester.run('unbounded-fan-out: limiter suggestion needs the dependency', rule, {
  valid: [],
  invalid: [kept(missing, CALL)],
});
devOnly.tester.run('unbounded-fan-out: limiter suggestion needs a runtime dependency', rule, {
  valid: [],
  invalid: [kept(devOnly, CALL)],
});
commonjs.tester.run('unbounded-fan-out: p-limit 4 needs an ES module', rule, {
  valid: [],
  invalid: [kept(commonjs, CALL)],
});
oldCommonjs.tester.run('unbounded-fan-out: p-limit 3 in a CommonJS project', rule, {
  valid: [],
  invalid: [
    oldCommonjs.typed(CALL, [
      {
        messageId: 'unbounded',
        suggestions: [
          {
            messageId: 'useLimit',
            output: `import pLimit from 'p-limit';\nexport async function d(us: string[]) { const limit = pLimit(8); return Promise.allSettled(us.map((u) => limit(() => fetch(u)))); }`,
          },
        ],
      },
    ]),
  ],
});
