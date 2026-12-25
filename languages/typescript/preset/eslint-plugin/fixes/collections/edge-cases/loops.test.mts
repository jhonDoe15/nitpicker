import { typedCaseProject } from '../../../test-support/projects/typed-ts-project.mts';
import { rule as noConcat } from '../../../rules/collections/no-accumulator-concat.mts';

const header = 'declare function use(value: unknown): void;\n';
const { tester, typed } = typedCaseProject<{ messageId: string }[]>({
  prefix: 'nitpicker-loop-edges-',
  header,
});

const loop = (statement: string, before = '', keyword = 'let') =>
  `${before}${keyword} out: string[] = [];\nexport function f(xs: string[]) {\n  for (const x of xs) {\n` +
  `    ${statement}\n  }\n  return out;\n}`;
const local = (declaration: string, statement: string) =>
  `export function f(xs: string[]) {\n  ${declaration}\n  for (const x of xs) {\n` +
  `    ${statement}\n  }\n  return out;\n}`;

function declines(body: string, messageId: string) {
  return { ...typed(body, [{ messageId }]), output: null };
}

const concatBodies = [
  local('let out: string[] = [];\n  var out: string[];', 'out = out.concat(x);'),
  local('var out: string[] = [];\n  var out: string[] = [];', 'out = out.concat(x);'),
  local('let out: string[] = [];', 'out = out.concat(x);\n    out = [x].concat(out);'),
  local('let out: string[] = [];', "out = out.concat(x);\n    out = out['concat'](x);"),
  local('let out: string[] = [];', 'out = out.concat(x);\n    out = out?.concat(x);'),
  local('let out: string[] = [];', 'out = out.concat(x);\n    out = xs.concat(x);'),
  local("let out: string[] = [];\n  out = out.concat('first');", 'out = out.concat(x);'),
  local('let out: string[] = [];', 'out = out.concat(x, x);'),
  local('let out: string[] = [];', 'out = out.concat(x);\n    use(out.indexOf(x));'),
  local('let out: string[] = [];', 'out = out.concat(x);\n    out[0] = x;'),
  local('let out: string[] = [];', 'out = out.concat(x);\n    out.length = 0;'),
];
tester.run('no-accumulator-concat: loop concat suggestions that are not offered', noConcat, {
  valid: [],
  invalid: concatBodies.map((body) => declines(body, 'loopConcat')),
});

tester.run('no-accumulator-concat: a module level list', noConcat, {
  valid: [],
  invalid: [
    {
      ...typed(loop('out = out.concat(x);'), [{ messageId: 'loopConcat' }]),
      output: null,
    },
  ],
});
