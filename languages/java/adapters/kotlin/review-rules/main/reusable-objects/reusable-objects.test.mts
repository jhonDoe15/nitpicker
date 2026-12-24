import { REUSABLE_OBJECT_RULE } from '../../../../../catalog/rules/review-rule-names.mts';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import type { RuleFinding } from '../../test-support/facts.mts';
import { routed, run } from '../../test-support/facts.mts';
import { file, fn, importOf, recordedFiles, type Loose } from '../../test-support/loose-facts.mts';
import { KOTLIN_REUSABLE_OBJECT_MESSAGE, reusableObjectFindings } from './reusable-objects.mts';

const PROJECT = path.resolve(
  import.meta.dirname,
  '../../../../fixtures/kotlin-reusable-objects-project',
);
const FILE = 'src/main/kotlin/demo/formats/Formats.kt';
const files = recordedFiles(path.join(PROJECT, 'facts.json'));
const lines = readFileSync(path.join(PROJECT, FILE), 'utf8').split('\n');

function lineOf(fragment: string) {
  return lines.findIndex((text) => text.includes(fragment)) + 1;
}

function located(findings: RuleFinding[]) {
  return findings.map(({ symbol, location }) => `${symbol} ${String(location.line)}`);
}

describe('ReusableObjectPerCall on Kotlin sources', () => {
  const findings = run(reusableObjectFindings, files);

  it('reports a shareable object built in a function that runs on every call', () => {
    expect(located(findings)).toEqual([
      `Formats.toJson.ObjectMapper ${String(lineOf('fun toJson'))}`,
      `Formats.local.jacksonObjectMapper ${String(lineOf('val mapper = jacksonObjectMapper()'))}`,
      `Formats.day.ofPattern ${String(lineOf('ofPattern("yyyy-MM-dd")'))}`,
      `Formats.constantDay.ofPattern ${String(lineOf('fun constantDay'))}`,
      `Formats.gson.Gson ${String(lineOf('fun gson'))}`,
      `Formats.decode.Json ${String(lineOf('fun decode'))}`,
      `Formats.words.Regex ${String(lineOf('fun words'))}`,
      `Formats.digits.toRegex ${String(lineOf('fun digits'))}`,
      `Formats.quoted.compile ${String(lineOf('fun quoted'))}`,
      `Formats.unmarshal.newInstance ${String(lineOf('JAXBContext.newInstance(Formats::class.java)'))}`,
      `Formats.Companion.shared.ObjectMapper ${String(lineOf('fun shared'))}`,
    ]);
    expect(findings[0]?.message).toBe(
      routed(KOTLIN_REUSABLE_OBJECT_MESSAGE, REUSABLE_OBJECT_RULE, FILE),
    );
  });

  it.each([
    ['a top-level property', 'private val SHARED'],
    ['a constructor default and a property initialiser', 'class Formats(private val gson'],
    ['a lazy delegate', 'by lazy'],
    ['an init block', 'started = ObjectMapper()'],
    ['a pattern from a parameter', 'fun dynamicDay'],
    ['a regex from a parameter', 'fun dynamicRegex'],
    ['a getOrPut cache', 'contexts.getOrPut'],
    ['a function that returns the object', 'lazyMapper ?: ObjectMapper()'],
    ['an assignment to a property', 'lazyMapper = ObjectMapper()\n'],
    ['a @PostConstruct function', 'started = jacksonObjectMapper()'],
    ['a companion property', 'val COMPANION'],
    ['main', 'println(ObjectMapper()'],
    ['a type from a parameter', 'JAXBContext.newInstance(type)'],
    ['a factory with an inferred type', 'fun inferred()'],
    ['a function that returns a supplier', 'fun supplier()'],
  ])('leaves %s alone', (_, fragment) => {
    const first = fragment.split('\n')[0] ?? '';
    const line = lines.findIndex((text) => text.includes(first)) + 1;

    expect(line).toBeGreaterThan(0);
    expect(findings.map(({ location }) => location.line)).not.toContain(line);
  });

  it('leaves test sources alone', () => {
    const tests = files.map((entry) => ({ ...entry, test: true }));

    expect(run(reusableObjectFindings, tests)).toEqual([]);
  });
});

describe('ReusableObjectPerCall inside lambdas', () => {
  const load = { id: 1, k: 'fun', name: 'load', line: 1 };

  function built(lambdaScopes: Loose[], scope: number): string[] {
    const facts = file({
      imports: [importOf('com.google.gson.Gson')],
      functions: [fn('load'), fn('get', { line: 3 })],
      scopes: [load, ...lambdaScopes],
      invocations: [{ line: 5, scope, name: 'Gson', arguments: [] }],
    });
    return located(run(reusableObjectFindings, [facts]));
  }

  it('allows an object built once by a caching call', () => {
    expect(built([{ id: 2, k: 'lambda', parent: 1, host: 'getOrPut' }], 2)).toEqual([]);
  });

  it.each([
    ['a lambda of a call that does not cache', { host: 'map' }],
    ['a lambda passed to no call', {}],
  ])('reports an object built in %s', (_, host) => {
    expect(built([{ id: 2, k: 'lambda', parent: 1, ...host }], 2)).toEqual(['load.Gson 5']);
  });

  it('reports an object built on each call of a function inside a cached value', () => {
    const cached = { id: 2, k: 'lambda', parent: 1, host: 'lazy' };
    const get = { id: 3, k: 'fun', parent: 2, name: 'get', line: 3 };

    expect(built([cached, get], 3)).toEqual(['get.Gson 5']);
  });
});
