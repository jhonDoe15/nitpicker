import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { file, fn, klass, property, type Loose } from '../../test-support/loose-facts.mts';
import { findingFactory } from '../../finding/review-finding.mts';
import { fixtureFacts, springFindings } from '../test-support/spring-test-facts.mts';
import { REPOSITORY_WRITES, WRITE_VERB } from './writes.mts';

const FIXTURES = path.resolve(import.meta.dirname, '../../../../fixtures');
const PROJECT = path.join(FIXTURES, 'kotlin-spring-project');
const RULESET = path.resolve(import.meta.dirname, '../../../../../gradle/spring-ruleset.xml');
const files = fixtureFacts(path.join(FIXTURES, 'kotlin-spring-facts.json'));
const RULES = new Set([
  'SpringDataWriteWithoutTransaction',
  'SpringMultiWriteWithoutTransaction',
  'SpringCacheWriteInTransaction',
  'SpringLocalCacheWriteInTransaction',
  'SpringDataDerivedQuery',
]);
const RULE_BODY = /<rule name="(\w+)"[\s\S]*?<\/rule>/gu;

function ledger(folder: string): string[] {
  return springFindings(files, {
    finding: findingFactory(),
    manifest: { spring: true },
    projectFiles: files,
    projectRoot: PROJECT,
    javaRoots: ['src/main/java'],
  })
    .filter(({ path: file, rule }) => file.endsWith(`${folder}/Ledger.kt`) && RULES.has(rule))
    .map(({ location, rule, symbol }) => `${String(location.line)} ${rule} ${symbol}`);
}

function javaRules({ raw = false } = {}): Map<string, string> {
  const text = readFileSync(RULESET, 'utf8');
  return new Map(
    [...text.matchAll(RULE_BODY)].map(([body = '', name = '']) => [
      name,
      raw ? body : body.replaceAll(/\s+/gu, ' '),
    ]),
  );
}

function definition(body: string, name: string): string | undefined {
  return new RegExp(String.raw`\$${name} := (function\([\s\S]*?\n\})`, 'u').exec(body)?.[1];
}

describe('Spring writes and transactions in Kotlin', () => {
  it('reports writes without a transaction and cache writes inside one', () => {
    expect(ledger('bad')).toEqual([
      '25 SpringDataWriteWithoutTransaction EntryRepository.reset',
      '27 SpringDataWriteWithoutTransaction EntryRepository.deleteByVersion',
      '27 SpringDataDerivedQuery EntryRepository.deleteByVersion',
      '29 SpringDataWriteWithoutTransaction EntryRepository.removeAllByVersion',
      '29 SpringDataDerivedQuery EntryRepository.removeAllByVersion',
      '33 SpringDataDerivedQuery EntryNotes.deleteByVersion',
      '44 SpringMultiWriteWithoutTransaction EntryService.move',
      '49 SpringMultiWriteWithoutTransaction EntryService.replace',
      '54 SpringMultiWriteWithoutTransaction EntryService.settle',
      '59 SpringMultiWriteWithoutTransaction EntryService.purge',
      '64 SpringMultiWriteWithoutTransaction EntryService.tidy',
      '72 SpringMultiWriteWithoutTransaction EntryService.forgetBoth',
      '77 SpringMultiWriteWithoutTransaction EntryService.expire',
      '99 SpringCacheWriteInTransaction EntryCache.reprice.put',
      '100 SpringCacheWriteInTransaction EntryCache.reprice.evict',
      '104 SpringLocalCacheWriteInTransaction EntryCache.remember.put',
      '105 SpringLocalCacheWriteInTransaction EntryCache.remember.remove',
      '106 SpringLocalCacheWriteInTransaction EntryCache.remember.set',
      '108 SpringLocalCacheWriteInTransaction EntryCache.remember.putIfAbsent',
      '109 SpringLocalCacheWriteInTransaction EntryCache.remember.getOrPut',
      '110 SpringLocalCacheWriteInTransaction EntryCache.remember.set',
      '111 SpringLocalCacheWriteInTransaction EntryCache.remember.putAll',
      '112 SpringLocalCacheWriteInTransaction EntryCache.remember.invalidateAll',
      '113 SpringCacheWriteInTransaction EntryCache.remember.evict',
      '118 SpringCacheWriteInTransaction EntryCache.refresh',
      '121 SpringCacheWriteInTransaction EntryCache.rename',
      '124 SpringLocalCacheWriteInTransaction EntryCache.note.invalidate',
      '137 SpringLocalCacheWriteInTransaction EntryJobs.run.invalidate',
    ]);
  });

  it('passes transactional, either-or, after-commit and read-only forms', () => {
    expect(ledger('good')).toEqual([]);
  });

  it('shares one write list with the Java rules', () => {
    const quoted = REPOSITORY_WRITES.map((name) => `'${name}'`).join(', ');
    const verb = WRITE_VERB.source.replaceAll('(?:', '(');
    const rules = javaRules();
    const users = [
      'SpringTransactionalReadOnlyWrite',
      'SpringMultiWriteWithoutTransaction',
      'SpringLocalCacheWriteInTransaction',
    ];

    expect(users.filter((name) => !rules.get(name)?.includes(quoted))).toEqual([]);
    expect(
      [...users, 'SpringDataRowWriteInLoop'].filter(
        (name) => !rules.get(name)?.includes(`'${verb}'`),
      ),
    ).toEqual([]);
  });

  it.each<[string, string[]]>([
    [
      'write',
      [
        'SpringTransactionalReadOnlyWrite',
        'SpringMultiWriteWithoutTransaction',
        'SpringLocalCacheWriteInTransaction',
      ],
    ],
    ...['writing', 'runsInTransaction', 'inTransaction'].map((name): [string, string[]] => [
      name,
      ['SpringCacheWriteInTransaction', 'SpringLocalCacheWriteInTransaction'],
    ]),
  ])('keeps the Java $%s function the same in every rule that copies it', (name, users) => {
    const rules = javaRules({ raw: true });
    const copies = users.map((rule) => definition(rules.get(rule) ?? '', name));

    expect(copies.map((copy) => copy?.startsWith('function('))).toEqual(users.map(() => true));
    expect(new Set(copies).size).toBe(1);
  });
});

const IMPORTS = [
  'org.springframework.transaction.annotation.Transactional',
  'org.springframework.cache.Cache',
  'org.springframework.cache.CacheManager',
  'org.springframework.cache.annotation.CacheEvict',
  'org.springframework.cache.annotation.Caching',
  'org.springframework.jdbc.core.JdbcTemplate',
  'org.springframework.stereotype.Service',
  'java.io.IOException',
].map((imported) => ({ path: imported, all: false }));
const LOCAL_IMPORT = { path: 'com.github.benmanes.caffeine.cache.Cache', all: false };
const annotation = (name: string, ...args: Loose[]): Loose => ({
  name,
  type: name,
  arguments: args,
});
const arg = (name: string | undefined, text: string): Loose => ({ name, text });
const TRANSACTIONAL = annotation('Transactional');
const jakarta = (...args: Loose[]): Loose =>
  annotation('jakarta.transaction.Transactional', ...args);
const SERVICE = annotation('Service');
const method = (name: string, line: number, overrides: Loose = {}): Loose =>
  fn(name, { owner: 'Ledger', line, annotationEntries: [TRANSACTIONAL], ...overrides });
const invoke = (line: number, scope: number, name: string, overrides: Loose = {}): Loose => ({
  line,
  scope,
  name,
  arguments: [],
  ...overrides,
});
const CLASS_SCOPE = { id: 0, k: 'class', name: 'Ledger', qualified: 'Ledger' };
const funScope = (id: number, name: string, line: number): Loose => ({
  id,
  parent: 0,
  k: 'fun',
  name,
  line,
});
const PERSIST = invoke(11, 1, 'update', { receiver: 'jdbc' });

function ledgerFile({
  classAnnotations = [SERVICE],
  imports = IMPORTS,
  functions = [method('save', 10)],
  scopes = [],
  invocations = [],
  ...rest
}: {
  classAnnotations?: Loose[];
  imports?: Loose[];
  functions?: Loose[];
  scopes?: Loose[];
  invocations?: Loose[];
  [field: string]: unknown;
}): Loose {
  return file({
    imports,
    classes: [klass('Ledger', { annotations: classAnnotations })],
    properties: [
      property('jdbc', 'Ledger', { type: 'JdbcTemplate' }),
      property('cache', 'Ledger', { type: 'Cache' }),
      property('caches', 'Ledger', { type: 'CacheManager' }),
      property('memo', 'Ledger', { type: undefined, initializer: 'mutableMapOf' }),
      property('plain', 'Ledger', { type: undefined }),
    ],
    functions,
    scopes: [CLASS_SCOPE, funScope(1, 'save', 10), ...scopes],
    invocations,
    locals: [],
    catches: [],
    literals: [],
    nullReturns: [],
    exceptionUses: [],
    throws: [],
    ...rest,
  });
}

function reported(rule: string, facts: Loose): string[] {
  return springFindings([facts], {
    finding: findingFactory(),
    manifest: { spring: true },
    projectFiles: [facts],
    projectRoot: '/missing',
    javaRoots: [],
  })
    .filter((found) => found.rule === rule)
    .map(({ location, symbol }) => `${String(location.line)} ${symbol}`);
}

describe('a swallowed transaction exception', () => {
  const rule = 'SpringNoSwallowedTransactionException';
  const run = (overrides: Loose = {}) => invoke(11, 1, 'runCatching', overrides);
  const found = (invocations: Loose[], scopes: Loose[] = []) =>
    reported(rule, ledgerFile({ invocations, scopes }));
  const swallowed = ['11 Ledger.save.runCatching'];

  it.each([
    ['getOrThrow later in the chain', run({ after: ['getOrThrow'] })],
    ['a throwing handler later in the chain', run({ afterThrowing: ['onFailure'] })],
  ])('is rethrown by %s', (_name, invocation) => {
    expect(found([invocation])).toEqual([]);
  });

  it('is rethrown by a throwing handler of the variable that holds the result', () => {
    const handled = invoke(12, 1, 'onFailure', { receiver: 'result', throwing: true });

    expect(found([run({ assignedTo: 'result' }), handled])).toEqual([]);
  });

  it('is not rethrown by a later handler that does not throw', () => {
    expect(found([run({ after: ['map'], afterThrowing: ['map'] })])).toEqual(swallowed);
  });

  it.each([
    ['lambda', { k: 'lambda', host: 'let' }],
    ['object', { k: 'object' }],
  ])('is not looked for inside a %s of the transaction', (_name, scope) => {
    const nested = { id: 2, parent: 1, ...scope };

    expect(found([invoke(11, 2, 'runCatching')], [nested])).toEqual([]);
  });

  it('is looked for inside a block that is not a boundary', () => {
    expect(found([invoke(11, 2, 'runCatching')], [{ id: 2, parent: 1, k: 'loop' }])).toEqual(
      swallowed,
    );
  });
});

describe('a checked exception that does not roll back', () => {
  const rule = 'SpringTransactionalCheckedRollback';
  const thrown = [{ scope: 1, type: 'java.io.IOException' }];

  it('takes the transaction of the class for a public function only', () => {
    const inClass = (visibility: string) =>
      ledgerFile({
        classAnnotations: [SERVICE, TRANSACTIONAL],
        functions: [method('save', 10, { annotationEntries: [], visibility })],
        throws: thrown,
      });

    expect(reported(rule, inClass('public'))).toEqual(['10 Ledger.save']);
    expect(reported(rule, inClass('private'))).toEqual([]);
  });

  it('reads a Throws annotation of a function in a file without throw facts', () => {
    const declared = ledgerFile({
      functions: [
        method('save', 10, {
          annotationEntries: [
            TRANSACTIONAL,
            annotation('Throws', arg(undefined, 'IOException::class')),
          ],
        }),
      ],
      throws: undefined,
    });

    expect(reported(rule, declared)).toEqual(['10 Ledger.save']);
  });
});

describe('a cache written inside a transaction', () => {
  const spring = 'SpringCacheWriteInTransaction';
  const local = 'SpringLocalCacheWriteInTransaction';
  const write = (receiver: string | undefined, name = 'put', overrides: Loose = {}) =>
    invoke(12, 1, name, { receiver, ...overrides });
  const found = (rule: string, invocations: Loose[], overrides: Loose = {}) =>
    reported(rule, ledgerFile({ invocations: [PERSIST, ...invocations], ...overrides }));
  const put = ['12 Ledger.save.put'];

  it('finds a Spring cache held or looked up through its manager', () => {
    expect(found(spring, [write('cache')])).toEqual(put);
    expect(found(spring, [write('caches.getCache("a")')])).toEqual(put);
    expect(found(spring, [write('unknown')])).toEqual([]);
    expect(found(spring, [write(undefined)])).toEqual([]);
  });

  it('counts an evicting @Caching annotation', () => {
    const declared = ledgerFile({
      functions: [
        method('save', 10, {
          annotationEntries: [TRANSACTIONAL, annotation('Caching', arg('evict', '[]'))],
        }),
      ],
    });

    expect(reported(spring, declared)).toEqual(['10 Ledger.save']);
  });

  it('finds a map field filled from a write', () => {
    const fill = (receiver: string | undefined) =>
      write(receiver, 'put', { arguments: [arg(undefined, 'jdbc.update("x")')] });

    expect(found(local, [fill('memo')])).toEqual(put);
    expect(found(local, [fill('this.memo')])).toEqual(put);
    expect(found(local, [fill('plain')])).toEqual([]);
    expect(found(local, [fill('other.memo')])).toEqual([]);
    expect(found(local, [fill(undefined)])).toEqual([]);
  });

  it('finds a local cache written directly, through its map view or by a loader', () => {
    const imports = [LOCAL_IMPORT, IMPORTS[0] ?? {}, IMPORTS[5] ?? {}];
    const loader = [arg(undefined, 'key'), arg(undefined, 'jdbc.update("x")')];

    expect(found(local, [write('cache')], { imports })).toEqual(put);
    expect(found(local, [write('cache.asMap()')], { imports })).toEqual(put);
    expect(found(local, [write(undefined)], { imports })).toEqual([]);
    expect(found(local, [write('cache', 'get', { arguments: loader })], { imports })).toEqual([
      '12 Ledger.save.get',
    ]);
  });
});

describe('which functions run in a writing transaction', () => {
  const rule = 'SpringLocalCacheWriteInTransaction';
  const imports = [LOCAL_IMPORT, IMPORTS[0] ?? {}, IMPORTS[6] ?? {}];
  const written = (scope = 1) => invoke(12, scope, 'put', { receiver: 'cache' });
  const found = (overrides: Loose) => reported(rule, ledgerFile({ imports, ...overrides }));
  const on = (entries: Loose[], classAnnotations: Loose[] = [SERVICE]) =>
    found({
      classAnnotations,
      functions: [method('save', 10, { annotationEntries: entries })],
      invocations: [written()],
    });
  const put = ['12 Ledger.save.put'];

  it('reads the Jakarta propagation by position or name', () => {
    expect(on([jakarta()])).toEqual(put);
    expect(on([jakarta(arg(undefined, 'TxType.NEVER'))])).toEqual([]);
    expect(on([jakarta(arg('value', 'TxType.SUPPORTS'))])).toEqual([]);
  });

  it('inherits either annotation of the class', () => {
    expect(on([], [SERVICE, TRANSACTIONAL])).toEqual(put);
    expect(on([], [SERVICE, jakarta()])).toEqual(put);
    expect(on([], [SERVICE, jakarta(arg('value', 'TxType.NEVER'))])).toEqual([]);
    expect(on([])).toEqual([]);
  });

  it('runs a lambda without a host in the transaction of its function', () => {
    const lambda = { id: 2, parent: 1, k: 'lambda' };

    expect(found({ invocations: [written(2)], scopes: [lambda] })).toEqual(put);
  });
});

describe('a repository that inherits its transaction', () => {
  const rule = 'SpringDataWriteWithoutTransaction';
  const imports = [
    'org.springframework.data.jpa.repository.JpaRepository',
    'org.springframework.data.jpa.repository.Modifying',
    'org.springframework.transaction.annotation.Transactional',
  ].map((path) => ({ path, all: false }));
  const contract = (name: string, supers: string[], annotations: Loose[] = []) =>
    klass(name, { kind: 'interface', supers, annotations });

  const store = contract('Store', ['JpaRepository<Row, Long>', 'Base0']);
  const found = (depth: number): string[] => {
    const chain = Array.from({ length: depth }, (_, index) =>
      contract(
        `Base${String(index)}`,
        index + 1 < depth ? [`Base${String(index + 1)}`] : [],
        index + 1 < depth ? [] : [{ name: 'Transactional', arguments: [] }],
      ),
    );
    const facts = ledgerFile({
      imports,
      functions: [
        method('wipe', 30, {
          owner: 'Store',
          hasBody: false,
          annotationEntries: [annotation('Modifying')],
        }),
      ],
    });
    return reported(rule, { ...facts, classes: [store, ...chain] });
  };

  it('stops looking after sixteen declared types', () => {
    expect(found(2)).toEqual([]);
    expect(found(20)).toEqual(['30 Store.wipe']);
  });
});
