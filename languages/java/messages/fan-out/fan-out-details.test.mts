import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { FAN_OUT_LEAD, FAN_OUT_RULE, fanOutDetail, withFanOutDetails } from './fan-out-details.mts';

const FILE = 'src/main/java/shop/Prefetch.java';
const RULESET = path.resolve(import.meta.dirname, '../../gradle/pmd-main-ruleset.xml');
const REST = ', with no bound on how many run together.';
type Fan = {
  tool: string;
  rule: string;
  path: string;
  identity: string;
  message: string;
  classification: string;
  location: { line: number };
};

const roots: string[] = [];

function finding(line: number, rule = FAN_OUT_RULE): Fan {
  return {
    tool: 'pmd',
    rule,
    path: FILE,
    identity: `${rule}:${String(line)}`,
    message: `${FAN_OUT_LEAD}${REST}`,
    classification: 'enforceable',
    location: { line },
  };
}

function projectWith(text: string): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-fan-out-'));
  roots.push(root);
  mkdirSync(path.dirname(path.join(root, FILE)), { recursive: true });
  writeFileSync(path.join(root, FILE), text);
  return root;
}

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('fanOutDetail', () => {
  it('names the streamed collection and the task start', () => {
    const text = [
      'class A {',
      '  List<F> f() {',
      '    return this.urls.stream()',
      '        .map(u -> supplyAsync(() -> get(u)))',
      '        .toList();',
      '  }',
      '}',
    ].join('\n');

    expect(fanOutDetail(text, 3)).toBe(
      '`this.urls` starts `CompletableFuture.supplyAsync` for every element at once',
    );
  });

  it('names the iterated collection of an enhanced and an indexed for loop', () => {
    const text = [
      'for (final String url : page.urls()) {',
      '  pool.submit(() -> get(url));',
      '}',
      'for (int i = 0; i < urls.size(); i++) {',
      '  Thread.startVirtualThread(() -> get(urls.get(i)));',
      '}',
    ].join('\n');

    expect([fanOutDetail(text, 1), fanOutDetail(text, 4)]).toEqual([
      '`page.urls()` starts `ExecutorService.submit` for every element at once',
      '`urls` starts `Thread.startVirtualThread` for every element at once',
    ]);
  });

  it('describes the work of a helper it cannot see and stops at the end of the statement', () => {
    const text = 'ids.forEach(id -> fetchLater(id));\nother.submit(() -> run());\n';

    expect(fanOutDetail(text, 1)).toBe(
      '`ids` starts a task that makes a remote or message call for every element at once',
    );
  });

  it('reads call receivers, static streams, ranges and task lists', () => {
    const text = [
      'getUrls().stream().forEach(u -> supplyAsync(() -> get(u)));',
      'Arrays.stream(urls).forEach(u -> new Thread(() -> get(u)).start());',
      'return IntStream.range(0, urls.size()).mapToObj(i -> supplyAsync(() -> get(urls.get(i)))).toList();',
      'return everyone.invokeAll(tasks);',
      'for (String url : getUrls()) { Thread.ofVirtual().start(() -> get(url)); }',
    ].join('\n');

    expect([1, 2, 3, 4, 5].map((line) => fanOutDetail(text, line))).toEqual([
      '`getUrls()` starts `CompletableFuture.supplyAsync` for every element at once',
      '`urls` starts `Thread.start` for every element at once',
      '`urls` starts `CompletableFuture.supplyAsync` for every element at once',
      '`tasks` starts `ExecutorService.invokeAll` for every element at once',
      '`getUrls()` starts `Thread.Builder.start` for every element at once',
    ]);
  });

  it('names the task start that comes first in the source', () => {
    const text =
      'for (String u : urls) { pool.execute(() -> log(u)); supplyAsync(() -> get(u)); }\n';

    expect(fanOutDetail(text, 1)).toBe(
      '`urls` starts `Executor.execute` for every element at once',
    );
  });

  it('gives up when no collection is visible', () => {
    expect(fanOutDetail('futures.add(start());\n', 1)).toBeUndefined();
  });
});

describe('UnboundedFanOut ruleset message', () => {
  it('starts with the lead the details replace', () => {
    const ruleset = readFileSync(RULESET, 'utf8');
    const rule = ruleset.slice(ruleset.indexOf(`<rule name="${FAN_OUT_RULE}"`));

    expect(/message="([^"]*)"/u.exec(rule)?.[1]?.startsWith(FAN_OUT_LEAD)).toBe(true);
  });
});

describe('withFanOutDetails', () => {
  it('puts the names in front of the explanation and leaves other findings alone', () => {
    const root = projectWith(
      [
        'class A {',
        '  void f() {',
        '    for (String url : urls) {',
        '      pool.submit(() -> get(url));',
      ]
        .concat(['    }', '  }', '}'])
        .join('\n'),
    );
    const other = finding(3, 'ExhaustiveEnumPredicate');

    expect(withFanOutDetails([finding(3), other], { projectRoot: root })).toEqual([
      {
        ...finding(3),
        message: `\`urls\` starts \`ExecutorService.submit\` for every element at once${REST}`,
      },
      other,
    ]);
  });

  it('keeps the generic message without a project root or a readable source', () => {
    const root = projectWith('class A {}\n');

    expect(withFanOutDetails([finding(1)], { projectRoot: undefined })).toEqual([finding(1)]);
    expect(withFanOutDetails([finding(1)], { projectRoot: root })).toEqual([finding(1)]);
  });
});

function rulesetText(): string {
  return readFileSync(RULESET, 'utf8');
}

const SHARED = [
  ['$clientTypes', '$permit'],
  ['$sizes', '$mappers'],
  ['$collection', '$growing'],
];

function ruleText(name: string): string {
  const start = rulesetText().indexOf(`<rule name="${name}"`);
  return rulesetText().slice(start, rulesetText().indexOf('</rule>', start));
}

function between(text: string, from: string, to: string): string {
  const start = text.indexOf(`${from} :=`);
  return text.slice(start, text.indexOf(`${to} :=`, start)).trim();
}

describe('pmd/UnboundedReactiveFanOut', () => {
  const fanOut = ruleText(FAN_OUT_RULE);
  const reactive = ruleText('UnboundedReactiveFanOut');

  it.each(SHARED)(
    'recognizes remote calls and fixed collections as UnboundedFanOut does (%s)',
    (from, to) => {
      const shared = between(fanOut, from, to);

      expect(shared.length).toBeGreaterThan(100);
      expect(reactive.includes(shared)).toBe(true);
    },
  );

  it('names the defaults, the allowed forms and when an exception fits', () => {
    const message = /message="([^"]*)"/u.exec(reactive)?.[1];

    expect(message).toBe(
      [
        'This Reactor operator subscribes to a remote or message call for every element of a collection:',
        'Mono.zip, Mono.when and Flux.zip over a list built per element start every call at once,',
        'and flatMap or Flux.merge without a concurrency argument run up to 256 at once,',
        'so a large collection exhausts the connections or rate limit of the remote service.',
        'Pass a concurrency limit (flatMap(this::fetch, 8)), use concatMap for one call at a time,',
        'or buffer(20) and make one batch call per chunk;',
        'for a zip, use Flux.fromIterable(items).flatMap(this::fetch, 8).collectList().',
        'An exception fits only when the collection is always small.',
      ].join(' '),
    );
  });
});

describe('a fan-out finding whose file is gone', () => {
  it('keeps its generic message', () => {
    const findings = [finding(1)];

    expect(withFanOutDetails(findings, { projectRoot: projectWith('') + '/gone' })).toEqual(
      findings,
    );
  });
});
