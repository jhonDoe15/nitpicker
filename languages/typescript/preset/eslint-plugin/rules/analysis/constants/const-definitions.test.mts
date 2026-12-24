import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../../processes/require-process-timeout.mts';

const tester = typescriptRuleTester();
const inFile = (body: string) => ({
  filename: '/repo/src/main/features/a/adapters/x.ts',
  code: `import { execSync } from 'node:child_process'; ${body}`,
});
const withoutTimeout = (body: string) => ({
  ...inFile(body),
  errors: [{ messageId: 'missingTimeout', data: { method: 'execSync' } }],
});

tester.run('require-process-timeout reading options through constants and assertions', rule, {
  valid: [
    inFile('const o = { timeout: 1000 } as Options; execSync("make", o);'),
    inFile(
      'const o = { timeout: 1000 } as const; const p = o satisfies Options; execSync("make", p);',
    ),
    inFile('execSync("make", { ...({ timeout: 1000 } as Options) });'),
  ],
  invalid: [
    withoutTimeout('const o = { cwd: "." } as Options; execSync("make", o);'),
    withoutTimeout('const o = { cwd: "." } as const; const p = o!; execSync("make", p);'),
  ],
});
