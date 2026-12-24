import { typedTsProject } from '../../../test-support/projects/typed-ts-project.mts';
import { rule } from '../no-parameter-mutation.mts';

const project = typedTsProject('nitpicker-parameter-exemptions-', { typeScriptOnly: true });

function typed(code: string) {
  return { filename: project.write(code, 'ts'), code };
}

function changed(code: string, name: string) {
  return { ...typed(code), errors: [{ messageId: 'parameterMutation', data: { name } }] };
}

const lines = (...parts: readonly string[]) => parts.join('\n');
const options = 'type Options = { items: string[]; other: Options };';
const nested = (helper: string) =>
  lines(
    options,
    helper,
    'export function run(options: Options) {',
    '  const next = build(options);',
    '  next.items.push("a");',
    '}',
  );

project.tester.run('no-parameter-mutation exemptions and near misses', rule, {
  valid: [
    lines(
      'class Repo { rows: string[] = []; }',
      'class Service { repo = new Repo(); }',
      'export function run(service: Service) { service.repo.rows.push("a"); }',
    ),
    'export function f(names: string[], seen = new Set<string>()) { names.forEach((n) => n); seen.add("a"); }',
    'export function f(seen: Set<string>) { seen = new Set(seen); seen.add("a"); return seen; }',
    'export function resolveOptions(options: Record<string, number>) { options["a"] ??= 1; }',
    'export const fillOptions = (options: Record<string, number>) => { options["a"] ||= 1; };',
    'export function f(items: string[]) { Object.assign(); return items; }',
    lines(
      'export function f(items: string[], empty: boolean) {',
      '  let target = items;',
      '  if (empty) { done(); } else { target = []; }',
      '  target.push("a");',
      '}',
      'declare function done(): void;',
    ),
    nested('function build(first: Options, second?: Options) { return { ...second }; }'),
    nested('function build(source: Options) { return source.other; }'),
    nested('function build(source: Options): Options { throw new Error(source.items[0]); }'),
    lines(
      options,
      'declare const Wrapper: new (source: Options) => Options;',
      'export function run(options: Options) {',
      '  const next = new Wrapper(options);',
      '  next.items.push("a");',
      '}',
    ),
  ].map(typed),
  invalid: [
    changed(
      lines(
        'declare const Wrapped: new (source: Set<string>) => Set<string>;',
        'export function f(seen: Set<string>) { seen = new Wrapped(seen); seen.add("a"); }',
      ),
      'seen.add',
    ),
    changed(
      'export const handlers = [(options: Record<string, number>) => { options["a"] ??= 1; }];',
      'options[…]',
    ),
    changed(
      lines(
        'declare const rows: number[][];',
        'export const result = rows.map((row: number[]) => row.push(1));',
      ),
      'row.push',
    ),
    changed(
      lines(
        'declare const rows: number[][];',
        'export const result = rows.reduce((total: number, row: number[]) => total + row.push(1), 0);',
      ),
      'row.push',
    ),
    changed(
      lines(
        'declare const rows: string[][];',
        'export function collect(list: string[]) { list.push("x"); }',
        'export const all = rows.map(collect);',
      ),
      'list.push',
    ),
    changed(
      lines(
        'export function f(items: string[], empty: boolean) {',
        '  let target = items;',
        '  if (empty) { target.push("a"); } else { target = []; }',
        '  return target;',
        '}',
      ),
      'target.push',
    ),
    changed(
      lines(
        'export function f(items: string[]) {',
        '  let target = items;',
        '  target.push("a");',
        '  for (;;) { target = []; break; }',
        '}',
      ),
      'target.push',
    ),
    {
      ...typed(
        lines(
          'const shared: number[] = [];',
          'function add(list: number[] = shared) { list.push(1); }',
          'export function run(items: number[]) { add(items); }',
        ),
      ),
      errors: [{ messageId: 'helperMutation', data: { name: 'items', callee: 'add' } }],
    },
  ],
});
