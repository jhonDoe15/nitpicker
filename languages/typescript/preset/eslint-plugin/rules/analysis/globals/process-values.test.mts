import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../../modules/no-production-console.mts';

const tester = typescriptRuleTester();
const filename = '/repo/src/main/features/a/adapters/x.ts';
const inAdapter = (code: string) => ({ filename, code });
const stream = (code: string, name: string) => ({
  filename,
  code,
  errors: [{ messageId: 'streamOutsideRoot', data: { stream: name } }],
});
const aliases = Array.from(
  { length: 10 },
  (_value, index) => `const a${String(index + 1)} = a${String(index)};`,
).join(' ');

tester.run('no-production-console reading the process object', rule, {
  valid: [
    inAdapter('const { [name]: out } = process; out.write("x");'),
    inAdapter('const { child } = parent; child.stdout.write("x");'),
    inAdapter('declare const shim: Shim; shim.stdout.write("x");'),
    inAdapter(`const a0 = make(); ${aliases} a10.stdout.write("x");`),
    inAdapter('export class A { #process = fake(); run() { this.#process.stdout.write("x"); } }'),
  ],
  invalid: [
    stream('const { ["stdout"]: out } = process; out.write("x");', 'stdout'),
    stream('const { "stderr": out } = process; out.write("x");', 'stderr'),
  ],
});
