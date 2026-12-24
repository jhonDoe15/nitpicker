import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './cognitive-complexity.mts';

const tester = typescriptRuleTester();
const nested = (depth: number): string => (depth === 0 ? '' : `if (a) { ${nested(depth - 1)} }`);
const at = (column: number, endColumn: number) => [
  { messageId: 'tooComplex', column, endColumn, data: { value: '1', max: '0' } },
];

tester.run('cognitive-complexity locations and limit', rule, {
  valid: [`function f(a) { ${nested(5)} }`],
  invalid: [
    { code: 'class A { check(a) { if (a) {} } }', options: [0], errors: at(11, 16) },
    { code: 'run({ check(a) { if (a) {} } });', options: [0], errors: at(7, 12) },
    { code: 'class A { check = (a) => { if (a) {} }; }', options: [0], errors: at(11, 16) },
    { code: 'const f = (a) => { if (a) {} };', options: [0], errors: at(15, 17) },
    { code: 'run(function (a) { if (a) {} });', options: [0], errors: at(5, 13) },
    {
      code: `function f(a) { ${nested(6)} }`,
      errors: [{ messageId: 'tooComplex', data: { value: '21', max: '15' } }],
    },
  ],
});
