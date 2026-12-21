import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { readRustSources } from '../rust-sources.mts';
import type { RustContext } from '../../rust-types.mts';
import {
  engineFunctions,
  rustFunctionFindings,
  rustNearDuplicateFindings,
} from './engine-findings.mts';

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

  it('reports a pair of near-duplicate functions once, as near-duplicate', () => {
    const found = rustNearDuplicateFindings(context(root, engine), sources, {
      policy: {},
      functions: engineFunctions(context(root, engine), sources) ?? [],
    });

    expect(found.map(({ rule, path: file }) => `${rule} ${file}`)).toEqual([
      'near-duplicate src/lib.rs',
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

    expect(rustNearDuplicateFindings(given, sources, { policy: {}, functions })).toEqual([]);
  });
});

describe('without the engine', () => {
  it('reports nothing', () => {
    const root = tree({ 'src/lib.rs': nested('deep') });
    const sources = readRustSources(root);

    expect(
      rustFunctionFindings(context(root, 'off'), engineFunctions(context(root, 'off'), sources)),
    ).toEqual([]);
    expect(
      rustNearDuplicateFindings(context(root, 'off'), sources, { policy: {}, functions: [] }),
    ).toEqual([]);
  });
});
