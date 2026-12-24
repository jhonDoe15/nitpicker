import { cases, typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './require-readable-spacing.mts';

const ruleTester = typescriptRuleTester();

function lines(...parts: readonly string[]): string {
  return parts.join('\n');
}

ruleTester.run('require-readable-spacing', rule, {
  valid: [
    ...cases([
      lines("import a from 'a';", "import b from 'b';", '', 'const c = a + b;'),
      lines('const a = 1;', 'const b = 2;', 'export const c = 3;'),
      lines('type A = string;', 'type B = number;'),
      lines(
        'function f(a: string): string;',
        'function f(a: number): number;',
        'function f(a: unknown) {',
        '  return a;',
        '}',
      ),
      lines(
        'export function f(a: string): string;',
        'export function f(a: unknown) {',
        '  return a;',
        '}',
      ),
      lines('function f() {', '  const a = 1;', '  const b = 2;', '  use(a, b);', '}'),
      lines('function f() {', '  return 1;', '}'),
      lines('function f(a) {', '  if (!a) return undefined;', '  return a.b;', '}'),
      lines('function f(a) {', '  if (!a) return 1;', '  if (a.b) return 2;', '  return 3;', '}'),
      lines('function f() {', '  const a = 1;', '', '  // the result', '  return a;', '}'),
      lines('function f() {', '  const a = 1; // first', '', '  return a;', '}'),
      lines('function f() { const a = 1; return a; }'),
      lines('const a = 1;', '', '', 'function g() {}'),
      lines('function f() {', '  a();', '  b();', '}'),
      lines('export default function () {}', '', 'const a = 1;'),
    ]),
    { code: lines('interface A {', '  a: string;', '}', 'interface B {}'), filename: 'types.d.ts' },
  ],
  invalid: [
    {
      code: lines("import a from 'a';", 'const b = a;'),
      output: lines("import a from 'a';", '', 'const b = a;'),
      errors: [{ messageId: 'afterImports' }],
    },
    {
      code: lines('const a = 1;', 'function g() {}', 'class C {}'),
      output: lines('const a = 1;', '', 'function g() {}', '', 'class C {}'),
      errors: [{ messageId: 'declaration' }, { messageId: 'declaration' }],
    },
    {
      code: lines('export const a = 1;', '// the second binding', 'export const b = 2;'),
      output: lines('export const a = 1;', '', '// the second binding', 'export const b = 2;'),
      errors: [{ messageId: 'declaration', line: 3 }],
    },
    {
      code: lines('type A = string;', 'interface B {', '  a: A;', '}'),
      output: lines('type A = string;', '', 'interface B {', '  a: A;', '}'),
      errors: [{ messageId: 'declaration' }],
    },
    {
      code: lines('function f() {', '  const a = {', '    b: 1,', '  };', '  use(a);', '}'),
      output: lines('function f() {', '  const a = {', '    b: 1,', '  };', '', '  use(a);', '}'),
      errors: [{ messageId: 'multilineBinding' }],
    },
    {
      code: lines('function f() {', '  start();', '  const a = {', '    b: 1,', '  };', '}'),
      output: lines('function f() {', '  start();', '', '  const a = {', '    b: 1,', '  };', '}'),
      errors: [{ messageId: 'multilineBinding' }],
    },
    {
      code: lines(
        'function f(a) {',
        '  const b = a + 1;',
        '  if (b) {',
        '    use(b);',
        '  }',
        '  done();',
        '}',
      ),
      output: lines(
        'function f(a) {',
        '  const b = a + 1;',
        '',
        '  if (b) {',
        '    use(b);',
        '  }',
        '',
        '  done();',
        '}',
      ),
      errors: [{ messageId: 'controlFlow' }, { messageId: 'afterBlock' }],
    },
    {
      code: lines('function f() {', '  const a = 1;', '  // the result', '  return a;', '}'),
      output: lines('function f() {', '  const a = 1;', '', '  // the result', '  return a;', '}'),
      errors: [{ messageId: 'controlFlow', line: 4 }],
    },
    {
      code: lines('function f() {', '  const a = 1; // first', '  return a;', '}'),
      output: lines('function f() {', '  const a = 1; // first', '', '  return a;', '}'),
      errors: [{ messageId: 'controlFlow' }],
    },
    {
      code: lines('switch (a) {', '  case 1:', '    run();', '    return 2;', '}'),
      output: lines('switch (a) {', '  case 1:', '    run();', '', '    return 2;', '}'),
      errors: [{ messageId: 'controlFlow' }],
    },
    {
      code: lines('for (const a of b) {', '  use(a);', '}', 'end();'),
      output: lines('for (const a of b) {', '  use(a);', '}', '', 'end();'),
      errors: [{ messageId: 'afterBlock' }],
    },
  ],
});

ruleTester.run('require-readable-spacing in a static block', rule, {
  valid: cases([lines('class A {', '  static {', '    run();', '  }', '}')]),
  invalid: [],
});
