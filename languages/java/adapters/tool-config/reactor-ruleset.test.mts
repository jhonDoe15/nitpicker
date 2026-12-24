import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { configurationFiles } from '../java-analyzer.mts';
import {
  BLOCKING_REPOSITORIES as untypedBlockingRepositories,
  EVERY as untypedEvery,
  MEMBER_CALLS as untypedMemberCalls,
  STATIC_CALLS as untypedStaticCalls,
} from '../kotlin/review-rules/blocking/blocking-catalog.mts';
import { EVIDENCE_CALLS as untypedEvidenceCalls } from '../kotlin/scan/futures/evidence-calls.mts';
import {
  guidePages as untypedGuidePages,
  guideText as untypedGuideText,
} from '../../../../shared/reference/build/guide-pages.mts';
import { textsOf } from '../../../../shared/values/readers.mts';
import { ALLOWED_FORM_FIRST } from '../spring/test-support/allowed-form.mts';
import { byText as untypedByText } from '../../../../shared/text-order/by-text.mts';

const BLOCKING_REPOSITORIES: ReadonlySet<string> = untypedBlockingRepositories;
const EVERY: '*' = untypedEvery;
const EVIDENCE_CALLS: readonly { readonly names: string[]; readonly imports: string[] }[] =
  untypedEvidenceCalls;
const MEMBER_CALLS = untypedMemberCalls.map(({ types, names, requires }) => ({
  types: textsOf(types),
  names: names === EVERY ? EVERY : textsOf(names),
  requires,
}));
const STATIC_CALLS = untypedStaticCalls.map(({ owners, names }) => ({
  owners: textsOf(owners),
  names: names === EVERY ? EVERY : textsOf(names),
}));
const guidePages: (guide: string) => string[] = untypedGuidePages;
const guideText: (page: string) => string = untypedGuideText;
const byText: (left: string, right: string) => number = untypedByText;

const root = path.resolve(import.meta.dirname, '../../../..');
const ruleset = readFileSync(path.join(root, 'languages/java/gradle/reactor-ruleset.xml'), 'utf8');
const docs = guidePages('docs/java-preset.md').map(guideText).join('\n');
const RULE = /<rule name="(?<name>[A-Za-z]+)"[^>]*?\smessage="(?<message>[^"]*)"/g;
const rules = [...ruleset.matchAll(RULE)].map(({ groups }) => ({
  name: groups?.['name'] ?? '',
  message: groups?.['message'] ?? '',
}));
const blockingBody = ruleset.slice(
  ruleset.indexOf('$blocking := function'),
  ruleset.indexOf('$parallel := function'),
);
const alternatives = blockingBody.split(/\n {10}or /u);
const REPOSITORY = /data\.repository\./u;
const KOTLIN_ONLY_STATIC: string[] = [];
const JAVA_ONLY_STATIC = ['java.lang.Thread#sleep'];

function quoted(text: string): string[] {
  return [...text.matchAll(/'([^']+)'/gu)].map(([, value = '']) => value);
}

function javaMemberCalls() {
  return alternatives
    .filter(
      (part) => part.includes('typeIs(') && !REPOSITORY.test(part) && !part.includes('$reactive'),
    )
    .flatMap((part) => {
      const types = [...part.matchAll(/typeIs\('([^']+)'\)/gu)].map(([, type = '']) => type);
      const named = /^\(@MethodName = \(([^)]*)\)/u.exec(part.trim());
      const names = named === null ? ['*'] : quoted(named[1] ?? '');
      return types.flatMap((type) => names.map((name) => `${type}#${name}`));
    })
    .sort(byText);
}

function kotlinMemberCalls() {
  return MEMBER_CALLS.filter(({ requires }) => requires === undefined)
    .flatMap(({ types, names }) =>
      types.flatMap((type) =>
        names === EVERY ? [`${type}#*`] : names.map((name) => `${type}#${name}`),
      ),
    )
    .sort(byText);
}

function javaStaticCalls() {
  return [...blockingBody.matchAll(/matchesSig\('([^#]+)#(\w+)\(_\*\)'\)/gu)]
    .map(([, owner = '', name = '']) => `${owner}#${name === '_' ? '*' : name}`)
    .sort(byText);
}

function kotlinStaticCalls() {
  return STATIC_CALLS.flatMap(({ owners, names }) =>
    owners.flatMap((owner) =>
      names === EVERY ? [`${owner}#*`] : names.map((name) => `${owner}#${name}`),
    ),
  ).sort(byText);
}

describe('reactor-ruleset.xml', () => {
  it('is part of the Java analyzer cache key', () => {
    expect(configurationFiles().filter((file) => file.endsWith('reactor-ruleset.xml'))).toEqual([
      'languages/java/gradle/reactor-ruleset.xml',
    ]);
  });

  it('declares the Reactor rules, each with a unique name', () => {
    expect(rules.map(({ name }) => name)).toEqual([
      'ReactorBlockingInOperator',
      'ReactorBlockInReactiveMethod',
      'ReactorBlockWithoutTimeout',
      'ReactorCleanupSkippedOnCancel',
      'ReactorResourceNotReleasedOnCancel',
      'ReactiveSubscribeAndReturn',
      'ReactiveEagerFallback',
    ]);
    expect(ruleset.match(/<rule name=/g)).toHaveLength(rules.length);
  });

  it('leads every message with the allowed form and leaves the exception route to the gate', () => {
    expect(rules.filter(({ message }) => !ALLOWED_FORM_FIRST.test(message))).toEqual([]);
    expect(rules.filter(({ message }) => /nitpicker\.config|"exceptions"/u.test(message))).toEqual(
      [],
    );
    expect(rules.filter(({ message }) => /[{}]/u.test(message))).toEqual([]);
  });

  it('closes every message attribute once', () => {
    expect(ruleset.match(/message="[^"]*">/gu)).toHaveLength(rules.length);
    expect(ruleset.includes('""')).toBe(false);
  });

  it('names the offloading scheduler in the operator rule', () => {
    expect(rules.map(({ message }) => message.includes('Schedulers.boundedElastic()'))).toEqual([
      true,
      false,
      false,
      false,
      false,
      false,
      false,
    ]);
  });

  it('lists every rule in the Java preset docs', () => {
    expect(rules.filter(({ name }) => !docs.includes(`\`${name}\``))).toEqual([]);
  });
});

describe('the blocking calls of the Reactor rule and of the Kotlin coroutine rule', () => {
  it('name the same member calls, except the Kotlin-only extension functions', () => {
    expect(javaMemberCalls()).toEqual(kotlinMemberCalls());
  });

  it('name the same static calls, except Thread.sleep, which detekt reports in Kotlin', () => {
    expect(javaStaticCalls()).toEqual(
      [
        ...kotlinStaticCalls().filter((call) => !KOTLIN_ONLY_STATIC.includes(call)),
        ...JAVA_ONLY_STATIC,
      ].sort(byText),
    );
  });

  it('name the same block calls on Mono and Flux', () => {
    const block = alternatives.find((part) => part.includes('$reactive'));
    const kotlin = EVIDENCE_CALLS.find(({ imports }) => imports.includes('reactor.core.'));

    expect(quoted(/@MethodName = \(([^)]*)\)/u.exec(block ?? '')?.[1] ?? '')).toEqual(
      kotlin?.names,
    );
  });

  it('cover the Spring Data repositories the Kotlin rule treats as blocking', () => {
    const repositories = alternatives.find((part) => REPOSITORY.test(part));
    const java = [...(repositories ?? '').matchAll(/typeIs\('([^']+)'\)/gu)].map(
      ([, type = '']) => type,
    );

    expect(java.filter((type) => !BLOCKING_REPOSITORIES.has(type))).toEqual([]);
    expect(java).toEqual([
      'org.springframework.data.repository.Repository',
      'org.springframework.data.repository.query.QueryByExampleExecutor',
    ]);
  });
});
