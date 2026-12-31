import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { exceptionHint } from '../../../../../shared/rules/exceptions.mts';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { readRustSources } from '../rust-sources.mts';
import type { RustContext } from '../../rust-types.mts';
import { engineFunctions, rustFunctionFindings, rustUnitFindings } from './engine-findings.mts';

const tree = scratchTrees('nitpicker-rust-engine-structure-');
const hasEngine = findEngine({}) !== undefined;

function nested(name: string): string {
  return [
    `pub fn ${name}(a: i32, b: i32, c: i32, d: i32) -> i32 {`,
    '    if a > 0 {',
    '        if b > 0 {',
    '            if c > 0 {',
    '                return d;',
    '            }',
    '        }',
    '    }',
    '    0',
    '}',
    '',
  ].join('\n');
}

function longFunction(name: string, operator: string): string {
  const body = Array.from(
    { length: 12 },
    (_, index) =>
      `    total += values[${String(index)}] ${index === 3 ? operator : '*'} ${String(index + 1)};`,
  );
  return [
    `pub fn ${name}(values: &[i64]) -> i64 {`,
    '    let mut total = 0;',
    ...body,
    '    if total > 100 {',
    '        total -= 100;',
    '    }',
    '    total',
    '}',
    '',
  ].join('\n');
}

function context(root: string, engine: string): RustContext {
  return {
    projectRoot: root,
    liveRoot: root,
    environment: { NITPICKER_ENGINE: engine },
    timeoutMs: 60_000,
    targetDirectory: path.join(root, 'target'),
    snapshot: 'head',
  };
}

describe.skipIf(!hasEngine)('Rust function limits and near-duplicates from the engine', () => {
  const engine = findEngine({}) ?? '';
  const root = tree({
    'src/lib.rs': `${nested('deep')}${longFunction('first', '*')}${longFunction('second', '+')}`,
    'src/tests.rs':
      '#[cfg(test)]\nmod tests {\n    #[test]\n    fn deep_in_tests() {\n        if true { if true { if true {} } }\n    }\n}\n',
  });
  const sources = readRustSources(root);

  it('reports function limits with the shared rule ids', () => {
    const rules = rustFunctionFindings(
      context(root, engine),
      engineFunctions(context(root, engine), sources),
    ).map(({ rule, symbol }) => `${rule} ${String(symbol)}`);

    expect(rules).toEqual([
      'function-control-nesting-limit deep',
      'function-parameters-limit deep',
      'function-statements-limit first',
      'function-statements-limit second',
    ]);
    expect(rules.join('\n')).not.toContain('deep_in_tests');
  });

  it('leaves generated files out of function limits and condition rules', () => {
    const generatedRoot = tree({
      'src/generated/pbjson.rs': `${nested('deep')}pub fn redundant(flag: bool) -> bool {\n    if flag {\n        if flag { return true; }\n    }\n    false\n}\n`,
      'src/lib.rs': 'pub mod generated;\n',
    });
    const generatedSources = readRustSources(generatedRoot);
    const given = context(generatedRoot, engine);
    const functions = engineFunctions(given, generatedSources) ?? [];

    expect(rustFunctionFindings(given, functions, generatedSources)).toEqual([]);
    expect(rustUnitFindings(given, generatedSources, { policy: {}, functions })).toEqual([]);
  });

  it('reports a pair of near-duplicate functions once, as near-duplicate', () => {
    const found = rustUnitFindings(context(root, engine), sources, {
      policy: {},
      functions: engineFunctions(context(root, engine), sources) ?? [],
    });

    expect(found.map(({ rule, path: file }) => `${rule} ${file}`)).toEqual([
      'near-duplicate src/lib.rs',
    ]);
  });
});

describe.skipIf(!hasEngine)('copies that differ in types', () => {
  const engine = findEngine({}) ?? '';
  const load = (name: string, type: string, key: string) =>
    [
      `fn ${name}(source: &Source) -> Vec<${type}> {`,
      '    let mut found = Vec::new();',
      '    for line in source.lines() {',
      `        let item: ${type} = line.decode("${key}").unwrap_or_default();`,
      '        found.push(item);',
      '    }',
      '    found.sort();',
      '    found',
      '}',
      '',
    ].join('\n');

  const shared = 'Extract one function for both types, generic or over a shared trait or supertype';
  const rest = 'Pass in what it cannot get from the type, such as a constructor.';
  const exception =
    'If this is intended, add {"rule":"near-duplicate","paths":["src/lib.rs"],"reason":"..."} ' +
    'to "exceptions" in nitpicker.config.json.';

  it.each([
    [
      'only types',
      'one',
      '2 types (Vec<Beta> / Vec<Alpha> and Beta / Alpha)',
      ', and call it from both places.',
    ],
    [
      'types and values',
      'two',
      '1 value and 2 types (Vec<Beta> / Vec<Alpha>, Beta / Alpha and "two" / "one")',
      ', that takes the differing values as parameters, and call it from both places.',
    ],
  ])('advises a generic when they differ in %s', (_, key, difference, advice) => {
    const root = tree({
      'src/lib.rs': `${load('alphas', 'Alpha', 'one')}${load('betas', 'Beta', key)}`,
    });
    const sources = readRustSources(root);
    const given = context(root, engine);
    const [found] = rustUnitFindings(given, sources, {
      policy: {},
      functions: engineFunctions(given, sources) ?? [],
    });

    expect(found?.message).toBe(
      `betas is a copy of alphas (src/lib.rs:1) apart from ${difference}. ` +
        `${shared}${advice} ${rest} ${exception}`,
    );
  });
});

describe.skipIf(!hasEngine)('the receiver of a method', () => {
  const engine = findEngine({}) ?? '';
  const root = tree({
    'src/lib.rs': [
      'struct Sink;',
      'impl Sink {',
      '    fn borrowed(&mut self, a: u8, b: u8, c: u8) {}',
      '    fn boxed(self: Box<Self>, a: u8, b: u8, c: u8) {}',
      '    fn crowded(&self, a: u8, b: u8, c: u8, d: u8) {}',
      '}',
      '',
    ].join('\n'),
  });

  it('does not count `self` as a parameter', () => {
    const given = context(root, engine);
    const found = rustFunctionFindings(given, engineFunctions(given, readRustSources(root)));

    expect(found.map(({ rule, symbol }) => `${rule} ${String(symbol)}`)).toEqual([
      'function-parameters-limit Sink::crowded',
    ]);
  });
});

describe.skipIf(!hasEngine)('copies that differ in patterns and macros', () => {
  const engine = findEngine({}) ?? '';
  const read = (name: string, pattern: string, line: string) =>
    [
      `fn ${name}(value: Input, log: &mut Log) -> usize {`,
      `    let ${pattern}(item) = value;`,
      '    let mut total = item.first() + item.last();',
      '    for part in item.parts() {',
      '        total += part.size() * item.scale();',
      '    }',
      `    log.push(${line});`,
      '    total',
      '}',
      '',
    ].join('\n');
  const plain = 'format!("{total}")';
  const messages = (...copies: readonly string[]) => {
    const root = tree({ 'src/lib.rs': copies.join('') });
    const given = context(root, engine);
    const sources = readRustSources(root);
    return rustUnitFindings(given, sources, {
      policy: {},
      functions: engineFunctions(given, sources) ?? [],
    }).map(({ message }) => message);
  };
  const testing = (name: string, pattern: string) =>
    read(name, 'Alpha', plain).replace(
      '    total\n}',
      `    if let ${pattern} = item.state() {\n        log.push(extra);\n    }\n    total\n}`,
    );
  const matching = (name: string, arm: string) =>
    read(name, 'Alpha', plain).replace(
      '    total\n}',
      `    match item.state() {\n        ${arm} => log.push(extra),\n        _ => log.stop(),\n    }\n    total\n}`,
    );
  const brief = (name: string, arm: string) =>
    matching(name, arm).replace(`    log.push(${plain});\n`, '').replace(' * item.scale()', '');
  const hint = exceptionHint('near-duplicate', 'src/lib.rs');

  it('calls copies that match the same type the same, whatever they name its content', () => {
    const renamed = read('others', 'Alpha', plain).replaceAll('item', 'found');

    expect(messages(read('alphas', 'Alpha', plain), renamed)).toEqual([
      `others is a copy of alphas (src/lib.rs:1) apart from renamed names. Keep one, and call it from both places. ${hint}`,
    ]);
  });

  it.each([
    ['let', '12-16', read('one', 'Alpha', plain), read('two', 'Beta', plain)],
    ['if let', '15-19', testing('one', 'Beta(extra)'), testing('two', 'Gamma(extra)')],
    [
      'if let with fields',
      '15-19',
      testing('one', 'State::Open { extra }'),
      testing('two', 'State::Closed { extra }'),
    ],
    ['if let with constants', '15-19', testing('one', 'Some(ALPHA)'), testing('two', 'Some(BETA)')],
    ['match arm', '16-20', matching('one', 'Beta(extra)'), matching('two', 'Gamma(extra)')],
    ['match arm with constants', '16-20', matching('one', 'ALPHA'), matching('two', 'BETA')],
  ])('finds only the shared lines when a %s matches different types', (_, run, left, right) => {
    expect(messages(left, right)).toEqual([
      `two is a copy of one (src/lib.rs:1) in lines ${run} here and 3-7 there. Extract lines ${run} into one function, and call it from both places. ${hint}`,
    ]);
  });

  it('calls copies whose arms only name the content differently the same', () => {
    const renamed = brief('two', 'Beta(extra)').replaceAll('extra', 'found');

    expect(messages(brief('one', 'Beta(extra)'), renamed)).toEqual([
      `two is a copy of one (src/lib.rs:1) apart from renamed names. Keep one, and call it from both places. ${hint}`,
    ]);
  });

  it.each([
    ['a limit', 'extra > 3', 'extra > 5', '5 / 3'],
    ['a function', 'is_open(extra)', 'is_shut(extra)', 'is_shut / is_open'],
  ])('offers %s in the guard of an arm as a parameter', (_, left, right, shown) => {
    const guarded = (name: string, guard: string) => brief(name, `Beta(extra) if ${guard}`);

    expect(messages(guarded('one', left), guarded('two', right))).toEqual([
      `two is a copy of one (src/lib.rs:1) apart from 1 value (${shown}). Extract one function that takes the differing values as parameters, and call it from both places. ${hint}`,
    ]);
  });

  it('shows the macro calls the copies differ in', () => {
    const longer = read('others', 'Alpha', 'format!("{total} in all")');

    expect(messages(read('alphas', 'Alpha', plain), longer)).toEqual([
      `others is a copy of alphas (src/lib.rs:1) apart from 1 value (format!("{total} in all") / ${plain}). Extract one function that takes the differing values as parameters, and call it from both places. ${hint}`,
    ]);
  });
});

describe.skipIf(!hasEngine)('test code and odd file names', () => {
  const engine = findEngine({}) ?? '';
  const first = longFunction('tfirst', '*');
  const second = longFunction('tsecond', '+');
  const root = tree({
    'src/lib.rs': `#[cfg(test)]\nmod tests {\n${first}${second}}\n`,
    'src/back\\slash.rs': `${first}${second}`,
  });

  it('leaves out units in test modules that are not indented, and files with a backslash', () => {
    const sources = readRustSources(root);
    const given = context(root, engine);
    const functions = engineFunctions(given, sources) ?? [];

    expect(rustUnitFindings(given, sources, { policy: {}, functions })).toEqual([]);
  });
});

describe('without the engine', () => {
  it('reports nothing', () => {
    const root = tree({ 'src/lib.rs': nested('deep') });
    const sources = readRustSources(root);

    expect(
      rustFunctionFindings(context(root, 'off'), engineFunctions(context(root, 'off'), sources)),
    ).toEqual([]);
    expect(rustUnitFindings(context(root, 'off'), sources, { policy: {}, functions: [] })).toEqual(
      [],
    );
  });
});
