import {
  RECURSIVE_MAP_UPDATE_RULE,
  REVIEW_TOOL,
} from '../../../../../catalog/kotlin/rules/review-rule-names.mts';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import type { RuleFinding } from '../../test-support/facts.mts';
import type { Loose } from '../../test-support/loose-facts.mts';
import { file, fn, property } from '../../test-support/loose-facts.mts';
import { routed, run } from '../../test-support/facts.mts';
import { recordedFiles } from '../../test-support/loose-facts.mts';
import { recursiveMapUpdateFindings } from './recursive-map-update.mts';

const FIXTURES = path.resolve(import.meta.dirname, '../../../../fixtures');
const PROJECT = path.join(FIXTURES, 'kotlin-map-update-project');
const files = recordedFiles(path.join(FIXTURES, 'kotlin-map-update-facts.json'));
const FILE = 'src/main/kotlin/demo/orders/InFlight.kt';
const NESTED = 'src/main/kotlin/demo/orders/Batches.kt';

function lineIn(file: string, fragment: string) {
  const lines = readFileSync(path.join(PROJECT, file), 'utf8').split('\n');
  return lines.findIndex((text) => text.includes(fragment)) + 1;
}

function lineOf(fragment: string) {
  return lineIn(FILE, fragment);
}

function findingsIn(file: string) {
  return run(
    recursiveMapUpdateFindings,
    files.filter((entry) => entry.file === file),
    { declaredIn: files },
  );
}

function located(findings: RuleFinding[]) {
  return findings.map(({ symbol, location }) => `${symbol} ${String(location.line)}`);
}

describe('recursive map updates in Kotlin', () => {
  const findings = findingsIn(FILE);

  it('reports a change of the same map inside a compute, merge or concurrent getOrPut function', () => {
    expect(located(findings)).toEqual([
      `nested.inProgress ${String(lineOf('.whenComplete { _, _ -> inProgress.remove(k) }'))}`,
      `direct.counts ${String(lineOf('counts.put("other", 1)'))}`,
      `indexed.counts ${String(lineOf('counts["other"] = 1'))}`,
      `views.counts ${String(lineOf('this.counts.keys.remove("stale")'))}`,
      `minus.counts ${String(lineOf('counts -= "stale"'))}`,
      `getOrPutConcurrent.inProgress ${String(lineOf('{ load(key) }.whenComplete { _, _ -> inProgress.remove(key) }'))}`,
      `getOrPutDeclared.pending ${String(lineOf('pending.remove("old")'))}`,
      `reference.inProgress ${String(lineOf('::startAndForget'))}`,
      `helper.inProgress ${String(lineOf('{ startAndForget(it) }'))}`,
      `local.cache ${String(lineOf('cache.remove(k)'))}`,
    ]);
    expect(new Set(findings.map(({ rule }) => rule))).toEqual(new Set([RECURSIVE_MAP_UPDATE_RULE]));
  });

  it.each([
    ['the cleanup attached after computeIfAbsent returns', 'inProgress.remove(key, started)'],
    ['getOrPut on a map that is not concurrent', 'seen.remove("old")'],
    ['a change of another map', 'counts.remove(it) ?: 0'],
    ['reads of the same map', 'counts.getOrDefault("base", 0)'],
    ['a helper that changes a property a local shadows', '{ bump(it) }'],
    ['a change in the key expression', 'counts.remove(key).toString()'],
  ])('spares %s', (_, fragment) => {
    const line = lineOf(fragment);

    expect(line).toBeGreaterThan(0);
    expect(findings.map(({ location }) => location.line)).not.toContain(line);
  });

  it('names the map, the call and the allowed form, with the Java rule id and exception route', () => {
    const [first] = findings;

    expect(first?.tool).toBe(REVIEW_TOOL);
    expect(first?.message).toBe(
      routed(
        [
          'Change `inProgress` after `inProgress.computeIfAbsent` returns, not inside the function passed to it',
          'or a callback or same-class function that function starts: build the value there and attach the cleanup',
          'to the result (`inProgress.computeIfAbsent(key) { start(it) }.whenComplete { r, _ -> inProgress.remove(key, r) }`).',
          'A ConcurrentHashMap then throws IllegalStateException (Recursive update) or deadlocks,',
          'and a HashMap throws ConcurrentModificationException.',
        ].join(' '),
        RECURSIVE_MAP_UPDATE_RULE,
        FILE,
      ),
    );
  });

  it('explains that getOrPut stores the value after its function returns', () => {
    const getOrPut = findings.find(({ symbol }) => symbol === 'getOrPutConcurrent.inProgress');

    expect(getOrPut?.message).toBe(
      routed(
        [
          'Change `inProgress` after `inProgress.getOrPut` returns, not inside the function passed to it',
          'or a callback or same-class function that function starts: build the value there and attach the cleanup',
          'to the result (`inProgress.computeIfAbsent(key) { start(it) }.whenComplete { r, _ -> inProgress.remove(key, r) }`).',
          '`getOrPut` stores the value only after the function returns, so a change made inside it is lost or undone.',
        ].join(' '),
        RECURSIVE_MAP_UPDATE_RULE,
        FILE,
      ),
    );
  });

  it('tells a map of an inner class from the outer map of the same name, and stops at a with or apply receiver', () => {
    expect(located(findingsIn(NESTED))).toEqual([
      `outerThroughLabel.counts ${String(lineIn(NESTED, 'this@Batches.counts.remove(it)'))}`,
      `outer.counts ${String(lineIn(NESTED, 'fun outer('))}`,
    ]);
  });

  it('leaves test sources alone', () => {
    expect(
      run(
        recursiveMapUpdateFindings,
        files.map((entry) => ({ ...entry, test: true })),
      ),
    ).toEqual([]);
  });
});

describe('recursive map updates outside a class', () => {
  const lambda = { id: 2, parent: 1, k: 'lambda', host: 'computeIfAbsent', qualifier: 'cache' };
  const compute = { line: 2, scope: 1, name: 'computeIfAbsent', receiver: 'cache' };
  const invoke = (scope: number, name: string, receiver?: string) => ({
    line: 3,
    scope,
    name,
    receiver,
    arguments: [],
  });
  const found = (invocations: Loose[], scopes: Loose[], overrides: Loose = {}) =>
    run(recursiveMapUpdateFindings, [
      file({
        scopes,
        invocations: [{ ...compute, arguments: [] }, ...invocations],
        locals: [],
        ...overrides,
      }),
    ]).map(({ symbol }) => symbol);

  it('reports a change of a top level map with no enclosing function', () => {
    const scopes = [{ ...lambda, parent: undefined }];

    expect(found([invoke(2, 'put', 'cache')], scopes)).toEqual(['.cache']);
  });

  it('follows a top level helper that writes the map, not one that writes its own local', () => {
    const scopes = [
      { id: 1, k: 'fun', name: 'load', line: 1 },
      lambda,
      { id: 3, k: 'fun', name: 'evict', line: 8 },
    ];
    const functions = [fn('load', { line: 1 }), fn('evict', { line: 8 })];
    const calls = [invoke(2, 'evict')];
    const write = invoke(3, 'clear', 'cache');
    const properties = [property('cache', '')];

    expect(found([...calls, write], scopes, { functions, properties })).toEqual(['load.cache']);
    expect(
      found([...calls, write], scopes, {
        functions,
        properties,
        locals: [{ name: 'cache', scope: 3, line: 8 }],
      }),
    ).toEqual([]);
  });
});
