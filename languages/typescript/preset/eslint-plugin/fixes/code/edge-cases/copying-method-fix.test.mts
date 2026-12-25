import { typedCaseProject } from '../../../test-support/projects/typed-ts-project.mts';
import { rule } from '../../../rules/domain/no-mutating-method-in-domain.mts';

const { tester, typed } = typedCaseProject<never[]>({
  prefix: 'nitpicker-copying-method-',
  lib: ['ES2023'],
});

const sorted = [{ messageId: 'mutatingMethod', data: { owner: 'Array', method: 'sort' } }];
const code = (expression: string) =>
  `export const a = (xs: string[], o: { list: string[]; map(): string[] }) => ${expression};`;
const fixes = (before: string, after: string) => ({
  ...typed(code(before)),
  errors: sorted,
  output: code(after),
});
const declines = (before: string) => ({ ...typed(code(before)), errors: sorted, output: null });

tester.run('no-mutating-method-in-domain: sorting a fresh array', rule, {
  valid: [],
  invalid: [
    fixes("[...xs]['sort']()", "[...xs]['toSorted']()"),
    fixes("Array.from(xs)['sort']()", "Array.from(xs)['toSorted']()"),
    fixes("Object.keys(o)['sort']()", "Object.keys(o)['toSorted']()"),
    fixes("o.map()['sort']()", "o.map()['toSorted']()"),
    fixes("xs.slice()['sort']()", "xs.slice()['toSorted']()"),
    fixes("o.list.slice()['sort']()", "o.list.slice()['toSorted']()"),
    declines("o.list['sort']()"),
    declines("xs['sort']()"),
    declines('[...xs][`sort`]()'),
  ],
});
