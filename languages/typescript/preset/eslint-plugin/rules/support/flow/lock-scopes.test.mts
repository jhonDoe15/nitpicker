import { typedIoProject } from '../../../test-support/projects/typed-io-project.mts';
import { IO_PACKAGES } from '../../../test-support/projects/io-packages.mts';
import { cases, typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule as underLock } from '../../effects/no-remote-call-under-lock.mts';

function held(body: string) {
  return `await mutex.runExclusive(async () => { ${body} });`;
}

function reported(codes: readonly string[]) {
  return codes.map((code) => ({ code, errors: [{ messageId: 'lock' }] }));
}

typescriptRuleTester().run('no-remote-call-under-lock fill-once and lock owners', underLock, {
  valid: cases([
    held('if (state.ready) return; state.ready = await fetch(url);'),
    held('if (token) { throw new Error("cached"); } token = await fetch(url);'),
    held('if (token) throw new Error("cached"); token = await fetch(url);'),
    'await this.semaphore.runExclusive(async () => { await fetch(url); });',
    'async function run(semaphore) { await semaphore.runExclusive(async () => { await fetch(url); }); }',
    'const semaphore = makeSemaphore(); await semaphore.runExclusive(async () => { await fetch(url); });',
  ]),
  invalid: reported([
    held('if (busy) log(); token = await fetch(url);'),
    held('await new Promise(() => fetch(url));'),
    held('await new Deferred(); await fetch(url);'),
    held('if (cache.has(key)) return; cache.touch(key); await fetch(url);'),
  ]),
});

const { tester, typed } = typedIoProject(
  'lock-owners',
  'export declare class Gate { runExclusive<T>(work: () => Promise<T>): Promise<T>; }',
  {},
  {
    ...IO_PACKAGES,
    'generic-pool': 'export declare const pool: { acquire(work: () => unknown): Promise<void> };',
  },
);

function program(declaration: string, body: string) {
  return typed(`${declaration}\nexport async function run(url: string) { ${body} }`);
}

const WORK = 'async () => { await fetch(url); }';

tester.run('no-remote-call-under-lock with typed lock owners', underLock, {
  valid: [program("import { pool } from 'generic-pool';", `await pool.acquire(${WORK});`)],
  invalid: [
    {
      ...program(
        "import type { Gate } from './store';\ndeclare const gate: Gate;",
        `await gate.runExclusive(${WORK});`,
      ),
      errors: [{ messageId: 'lock' }],
    },
  ],
});
