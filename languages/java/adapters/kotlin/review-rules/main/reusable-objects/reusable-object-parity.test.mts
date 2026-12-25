import { REUSABLE_OBJECT_RULE } from '../../../../../catalog/rules/review-rule-names.mts';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  CACHING_CALLS,
  CONSTANT_PATTERN_FACTORIES,
  REUSABLE_CONSTRUCTORS,
  REUSABLE_FACTORIES,
  REUSABLE_RESULT_TYPES,
  SETUP_ANNOTATIONS,
  SETUP_METHODS,
} from '../../../../../messages/reuse/reusable-objects.mts';
import { REUSABLE_OBJECT_MESSAGE, STORING_CALLS } from './test-support/reusable-object-texts.mts';

function byText(left: string, right: string) {
  return left.localeCompare(right);
}

const RULE_FILE = path.resolve(
  import.meta.dirname,
  `../../../../../gradle/rulesets/pmd-main-ruleset/${REUSABLE_OBJECT_RULE}.xml`,
);
const rule = readFileSync(RULE_FILE, 'utf8');
const xpath = rule.slice(rule.indexOf('<![CDATA['), rule.indexOf(']]>'));

function section(from: string, to?: string) {
  const start = xpath.indexOf(from);
  return xpath.slice(start, to === undefined ? undefined : xpath.indexOf(to, start + 1));
}

function typesIn(text: string) {
  return [...text.matchAll(/typeIs\('([^']+)'\)/gu)].map(([, type]) => type ?? '').sort(byText);
}

function listOf(name: string) {
  const match = new RegExp(`\\$${name} := \\(([^)]*)\\)`, 'u').exec(xpath);
  return [...(match?.[1] ?? '').matchAll(/'([^']+)'/gu)].map(([, value]) => value ?? '');
}

function methodNames(text: string) {
  const match = /@MethodName = (?:\(([^)]*)\)|'([^']+)')/u.exec(text);
  return match?.[1] === undefined
    ? [match?.[2] ?? '']
    : [...match[1].matchAll(/'([^']+)'/gu)].map(([, value]) => value ?? '');
}

function factoryPairs() {
  const calls = section('| //MethodCall[@MethodName', '| //MethodCall[pmd-java:matchesSig');
  return calls
    .split('| //MethodCall')
    .filter((part) => part.includes('@MethodName'))
    .flatMap((part) =>
      typesIn(part).flatMap((type) => methodNames(part).map((name) => `${type}#${name}`)),
    )
    .sort(byText);
}

describe('ReusableObjectPerCall: the Java rule and the shared type list agree', () => {
  it('uses the shared message', () => {
    expect(/message="([^"]*)"/u.exec(rule)?.[1]).toBe(REUSABLE_OBJECT_MESSAGE);
  });

  it('builds the listed constructors', () => {
    expect(typesIn(section('//ConstructorCall', '| //MethodCall'))).toEqual(
      [...REUSABLE_CONSTRUCTORS].sort(byText),
    );
  });

  it('calls the listed factories', () => {
    const expected = REUSABLE_FACTORIES.flatMap(([type, names]) =>
      (Array.isArray(names) ? names : []).map((name: string) => `${type}#${name}`),
    ).sort(byText);

    expect(factoryPairs()).toEqual(expected);
  });

  it('checks the listed constant-pattern factories', () => {
    const signatures = [...xpath.matchAll(/matchesSig\('([^#']+)#(\w+)\(/gu)].map(
      ([, type, name]) => [type, [name]],
    );

    expect(signatures).toEqual(CONSTANT_PATTERN_FACTORIES);
  });

  it('allows the listed setup places, result types and caches', () => {
    expect(listOf('shared')).toEqual(REUSABLE_RESULT_TYPES);
    expect(listOf('caches')).toEqual(CACHING_CALLS);
    expect(listOf('stores')).toEqual(STORING_CALLS);
    expect(typesIn(section('$start :=', '$setupMethod :='))).toEqual(
      [...SETUP_ANNOTATIONS].sort(byText),
    );
    const named = /\$method\/@Name = \(([^)]*)\)/u.exec(section('$start :=', '$setupMethod :='));

    expect([...(named?.[1] ?? '').matchAll(/'([^']+)'/gu)].map(([, name]) => name)).toEqual(
      SETUP_METHODS,
    );
  });
});
