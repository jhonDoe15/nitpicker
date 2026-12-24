import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { readRustSources } from '../rust-sources.mts';
import { rustUnitFindings } from './engine-findings.mts';

const tree = scratchTrees('nitpicker-rust-engine-conditions-');
const engine = findEngine({}) ?? '';

function conditions(source: string): string[] {
  const root = tree({ 'src/lib.rs': source });
  const context = {
    projectRoot: root,
    liveRoot: root,
    environment: { NITPICKER_ENGINE: engine },
    timeoutMs: 60_000,
    targetDirectory: path.join(root, 'target'),
    snapshot: 'head' as const,
  };
  return rustUnitFindings(context, readRustSources(root), { policy: {}, functions: [] }).map(
    ({ rule, location }) => `${rule} ${String(location?.line)}`,
  );
}

function rust(...lines: string[]): string {
  return `${lines.join('\n')}\n`;
}

const REPORTED: readonly (readonly [string, string, string])[] = [
  [
    'a guard that returned already decides an operand',
    rust(
      'pub fn f(state: &str, total: u32) -> u32 {',
      '    if state == "new" { return total; }',
      '    if state == "new" && total > 1 { return 0; }',
      '    total',
      '}',
    ),
    'decided-condition 3',
  ],
  [
    'an else if arm that can never run',
    rust(
      'pub fn f(n: u32) -> u32 {',
      '    if n > 1 { 1 }',
      '    else if n > 2 { 2 }',
      '    else { 3 }',
      '}',
    ),
    'decided-condition 3',
  ],
  [
    'a check that the enclosing if already made',
    rust(
      'pub fn f(n: u32) -> u32 {',
      '    if n > 1 {',
      '        if n > 0 { return 1; }',
      '    }',
      '    0',
      '}',
    ),
    'decided-condition 3',
  ],
  [
    'a continue guard in a loop',
    rust(
      'pub fn f(items: &[u32], limit: u32) {',
      '    for &item in items {',
      '        if item > limit { continue; }',
      '        if item > limit { break; }',
      '    }',
      '}',
    ),
    'decided-condition 4',
  ],
  [
    'an operand that another operand covers',
    rust(
      'pub fn f(ready: bool, forced: bool) -> u32 {',
      '    if ready || (!ready && forced) { return 1; }',
      '    0',
      '}',
    ),
    'shorter-condition 2',
  ],
  [
    'a check that the bounds of an inclusive range already decide',
    rust('pub fn f(n: i32) {', '    for i in 0..=n {', '        if i >= 0 { g(i); }', '    }', '}'),
    'decided-condition 3',
  ],
];

const SILENT: readonly (readonly [string, string])[] = [
  [
    'a plain call named random after importing it',
    rust(
      'use rand::random;',
      'pub fn f(items: &[u32]) -> Option<&u32> {',
      '    if random() { return items.first(); }',
      '    items.last()',
      '}',
    ),
  ],
  [
    'a plain call named random from a glob import',
    rust(
      'use rand::prelude::*;',
      'pub fn f() -> u32 {',
      '    if random() { return 1; }',
      '    2',
      '}',
    ),
  ],
  [
    'a plain random call as an argument',
    rust('pub fn f(query: Query) -> Query {', '    query.order(random())', '}'),
  ],
  [
    'a value that a closure writes',
    rust(
      'pub fn f(mut ready: bool) -> u32 {',
      '    let mut flip = || ready = !ready;',
      '    if ready { return 1; }',
      '    flip();',
      '    if ready { return 2; }',
      '    3',
      '}',
    ),
  ],
  [
    'method calls, whatever their name',
    rust(
      'pub fn f(seen: &Countdown) -> u32 {',
      '    if seen.contains(0) { return 1; }',
      '    if seen.contains(0) { return 2; }',
      '    if seen.len() == 0 { return 3; }',
      '    if seen.len() == 0 { return 4; }',
      '    5',
      '}',
    ),
  ],
  [
    'macros',
    rust(
      'pub fn f(queue: &Queue) -> u32 {',
      '    if check!(queue) { return 2; }',
      '    if check!(queue) { return 3; }',
      '    4',
      '}',
    ),
  ],
  [
    'patterns that differ only in where the wildcard is',
    rust(
      'pub fn f(pair: (u32, u32)) -> u32 {',
      '    if let (0, _) = pair { return 1; }',
      '    if let (_, 0) = pair { return 2; }',
      '    3',
      '}',
    ),
  ],
  [
    'ranges, whose ends the tree does not tell apart',
    rust(
      'pub fn f(span: std::ops::Range<u32>, n: u32) -> u32 {',
      '    if span == (0..n) { return 1; }',
      '    if span == (..n) { return 2; }',
      '    3',
      '}',
    ),
  ],
  [
    'a field written through',
    rust(
      'pub fn f(job: &mut Job) -> u32 {',
      '    if job.done { return 1; }',
      '    job.done = true;',
      '    if job.done { return 2; }',
      '    3',
      '}',
    ),
  ],
  [
    'floating-point comparisons that NaN keeps apart',
    rust(
      'pub fn f(score: f64) -> u32 {',
      '    if score < 1.0 { return 1; }',
      '    if score >= 1.0 { return 2; }',
      '    3',
      '}',
    ),
  ],
  [
    'a shadowed name',
    rust(
      'pub fn f(n: u32) -> u32 {',
      '    if n > 1 { return 1; }',
      '    let n = n + 5;',
      '    if n > 1 { return 2; }',
      '    3',
      '}',
    ),
  ],
  [
    'a call of `{ f }`',
    rust('pub fn g() -> u32 {', '    if { f }() > 1 { return 1; }', '    2', '}'),
  ],
  [
    'a call of `unsafe { f }`',
    rust('pub fn g() -> u32 {', '    if unsafe { f }() > 1 { return 1; }', '    2', '}'),
  ],
  [
    'a call of `(if a > 0 { b } else { c })`',
    rust(
      'pub fn g() -> u32 {',
      '    if (if a > 0 { b } else { c })() > 1 { return 1; }',
      '    2',
      '}',
    ),
  ],
  [
    'a call of `(match a { _ => b })`',
    rust('pub fn g() -> u32 {', '    if (match a { _ => b })() > 1 { return 1; }', '    2', '}'),
  ],
  [
    'a call of `(loop { break f })`',
    rust('pub fn g() -> u32 {', '    if (loop { break f })() > 1 { return 1; }', '    2', '}'),
  ],
];

describe.skipIf(findEngine({}) === undefined)('Rust condition rules from the engine', () => {
  it.each(REPORTED)('reports %s', (_, source, expected) => {
    expect(conditions(source)).toEqual([expected]);
  });

  it.each(SILENT)('stays silent on %s', (_, source) => {
    expect(conditions(source)).toEqual([]);
  });
});
