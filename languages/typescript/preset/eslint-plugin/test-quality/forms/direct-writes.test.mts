import { rule } from '../fake-timers-require-restore.mts';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';

const filename = '/repo/test/state.test.ts';
const inTest = (body: string) => `it('a', () => { ${body} });`;

function reported(rows: readonly (readonly [string, string])[]) {
  return rows.map(([body, messageId]) => ({
    filename,
    code: inTest(body),
    errors: [{ messageId }],
  }));
}

typescriptRuleTester().run('fake-timers-require-restore writes it cannot trace', rule, {
  valid: [
    "const process = fake; it('a', () => { process.env.MODE = 'x'; });",
    "const process = fake; it('a', () => { process.env = {}; });",
    "const process = fake; it('a', () => { Object.assign(process.env, extra); });",
    inTest('Object.assign(globalThis, extra);'),
    inTest("Object.assign(window, 'ab');"),
    inTest('Reflect.set(globalThis, name, 1);'),
  ].map((code) => ({ filename, code })),
  invalid: reported([
    ["window.mode = 'x'; vi.stubGlobal(name, 1);", 'unrestoredGlobalWrite'],
    ["console.log = noop; vi.spyOn(api.logger, 'log');", 'unrestoredGlobalWrite'],
    ['console.log = noop; vi.spyOn(console, name);', 'unrestoredGlobalWrite'],
    ['let saved; process.env.MODE = saved;', 'unrestoredEnvWrite'],
    ["process.env.MODE = 'x';", 'unrestoredEnvWrite'],
  ]),
});
