import {
  BLOCKING_RULE,
  BLOCKING_TIMEOUT_RULE,
  SOURCE_TOOL,
} from '../../../../catalog/kotlin/rules/review-rule-names.mts';
import { describe, expect, it } from 'vitest';
import type { FileFacts } from '../test-support/facts.mts';
import { run, sourceRouted, summary } from '../test-support/facts.mts';
import type { Loose } from '../test-support/loose-facts.mts';
import { file, fn, klass } from '../test-support/loose-facts.mts';
import { blockingFindings, blockingMessage } from './blocking-findings.mts';
import { timeoutMessage } from './timeouts.mts';

const IMPORTS = [
  { path: 'kotlinx.coroutines.', alias: undefined, all: true },
  { path: 'java.nio.file.Files', alias: undefined, all: false },
];
const FILES = { path: 'java.nio.file.Files', alias: undefined, all: false };

const call = (name: string, overrides: Loose = {}) => ({
  line: 5,
  name,
  owner: 'Store',
  function: 'load',
  qualifier: undefined,
  staticOwner: undefined,
  receiverType: undefined,
  arguments: 1,
  ...overrides,
});
const filesCall = (name = 'readString', overrides: Loose = {}) =>
  call(name, { qualifier: 'Files', staticOwner: 'Files', ...overrides });
const timeout = (calls: unknown[], overrides: Loose = {}) => ({
  line: 4,
  builder: 'withTimeout',
  owner: 'Store',
  function: 'load',
  calls,
  references: [],
  whileLoops: 0,
  opaqueLoops: 0,
  ...overrides,
});
const source = (coroutines: unknown, overrides: Loose = {}) =>
  file({ imports: IMPORTS, coroutines, ...overrides });
const PROCESS = { path: 'java.lang.Process', alias: undefined, all: false };
const findingsFor = (coroutines: unknown, extra: FileFacts[] = [], overrides: Loose = {}) =>
  run(blockingFindings, [source(coroutines, overrides)], {
    declaredIn: [source(coroutines, overrides), ...extra],
  });

describe('blocking calls in Kotlin coroutine code', () => {
  it('reports a java.nio.file.Files call with the offload, the cancellation limit and the route', () => {
    const findings = findingsFor({ calls: [filesCall()], timeouts: [] });

    expect(summary(findings)).toEqual([`${BLOCKING_RULE} Store.load.Files.readString 5`]);
    expect(findings[0]?.tool).toBe(SOURCE_TOOL);
    expect(findings[0]?.message).toBe(
      sourceRouted(
        blockingMessage('Files.readString', 'Files is a blocking API', 'Store.load'),
        BLOCKING_RULE,
      ),
    );
  });

  it.each([
    [
      'a File extension on a declared File',
      call('readText', { qualifier: 'file', receiverType: 'File' }),
    ],
    [
      'a JDBC statement',
      call('executeQuery', { qualifier: 'st', receiverType: 'PreparedStatement' }),
    ],
    ['a Future get', call('get', { qualifier: 'future', receiverType: 'Future' })],
    [
      'a CountDownLatch await',
      call('await', { qualifier: 'latch', receiverType: 'CountDownLatch' }),
    ],
    ['a BlockingQueue take', call('take', { qualifier: 'queue', receiverType: 'BlockingQueue' })],
    ['a readLine', call('readLine', { arguments: 0 })],
  ])('reports %s', (_name, entry) => {
    const imports = [
      ...IMPORTS,
      ...['java.io.File', 'java.sql.PreparedStatement', 'java.util.concurrent.Future'].map(
        (path) => ({ path, all: false }),
      ),
      ...['java.util.concurrent.CountDownLatch', 'java.util.concurrent.BlockingQueue'].map(
        (path) => ({ path, all: false }),
      ),
    ];

    expect(
      findingsFor({ calls: [entry], timeouts: [] }, [], { imports }).map(({ rule }) => rule),
    ).toEqual([BLOCKING_RULE]);
  });

  it.each([
    [
      'Thread.sleep, which detekt reports',
      call('sleep', { qualifier: 'Thread', staticOwner: 'Thread' }),
    ],
    ['an unknown receiver type', call('get', { qualifier: 'x', receiverType: 'Thing' })],
    [
      'a File method when File is not java.io.File',
      call('readText', { qualifier: 'f', receiverType: 'Config' }),
    ],
    [
      'a repository declared with suspend methods',
      call('findAll', { qualifier: 'repo', receiverType: 'Orders' }),
    ],
    ['a plain function', call('compute')],
  ])('does not report %s', (_name, entry) => {
    expect(findingsFor({ calls: [entry], timeouts: [] })).toEqual([]);
  });

  it('does not report a program without recorded coroutine code or a test file', () => {
    expect(findingsFor(undefined)).toEqual([]);
    expect(findingsFor({ calls: [filesCall()], timeouts: [] }, [], { test: true })).toEqual([]);
  });

  it('keeps the same identity when the call moves to another line', () => {
    const at = (line: number) =>
      findingsFor({ calls: [filesCall('readString', { line })], timeouts: [] })[0]?.identity;

    expect(at(5)).toBe(at(40));
  });

  it('names an injected dispatcher, not Dispatchers.IO, as the allowed form', () => {
    expect(blockingMessage('Files.readString', 'Files is a blocking API', 'Store.load')).toBe(
      '`Files.readString` blocks the thread inside the coroutine code of `Store.load` (Files is a ' +
        'blocking API), so the other coroutines on that thread wait and cancellation cannot ' +
        'interrupt it. Run it in `withContext(ioDispatcher) { ... }` (`runInterruptible(ioDispatcher) ' +
        '{ ... }` for an interruptible wait such as `Future.get()`) with an injected ' +
        '`CoroutineDispatcher`, or call a suspending API instead.',
    );
    expect(timeoutMessage('withTimeout', 'Files.readString')).toBe(
      '`withTimeout` can cancel its block only at a suspension point, and this block has none: ' +
        '`Files.readString` runs to the end before the timeout can fire. Run the work in ' +
        '`withContext(ioDispatcher) { ... }` or `runInterruptible(ioDispatcher) { ... }` inside ' +
        'the block, with an injected `CoroutineDispatcher`, or call `ensureActive()` in the loop ' +
        'that does it.',
    );
  });

  it('keeps the owner in the identity, so two classes with a function of one name differ', () => {
    const [first, second] = findingsFor({
      calls: [filesCall(), filesCall('readString', { owner: 'Other' })],
      timeouts: [],
    });

    expect([first?.symbol, second?.symbol]).toEqual([
      'Store.load.Files.readString',
      'Other.load.Files.readString',
    ]);
    expect(first?.identity).not.toBe(second?.identity);
  });

  it('reports a RestClient request and a RestOperations call', () => {
    const imports = [
      ...IMPORTS,
      { path: 'org.springframework.web.client.RestClient', all: false },
      { path: 'org.springframework.web.client.RestOperations', all: false },
    ];
    const calls = [
      call('get', { qualifier: 'client', receiverType: 'RestClient', arguments: 0 }),
      call('getForObject', { qualifier: 'rest', receiverType: 'RestOperations' }),
      call('mutate', { qualifier: 'client', receiverType: 'RestClient', arguments: 0 }),
      call('toString', { qualifier: 'rest', receiverType: 'RestOperations', arguments: 0 }),
    ];

    expect(summary(findingsFor({ calls, timeouts: [] }, [], { imports }))).toEqual([
      `${BLOCKING_RULE} Store.load.RestClient.get 5`,
      `${BLOCKING_RULE} Store.load.RestOperations.getForObject 5`,
    ]);
  });

  it('resolves Process to the project class of the same package, not java.lang.Process', () => {
    const entry = call('waitFor', { qualifier: 'p', receiverType: 'Process', arguments: 0 });
    const own = file({ package: 'demo', classes: [klass('Process')] });

    expect(findingsFor({ calls: [entry], timeouts: [] }, [own])).toEqual([]);
    expect(findingsFor({ calls: [entry], timeouts: [] }).map(({ rule }) => rule)).toEqual([
      BLOCKING_RULE,
    ]);
    expect(
      findingsFor({ calls: [entry], timeouts: [] }, [own], { imports: [...IMPORTS, PROCESS] }).map(
        ({ rule }) => rule,
      ),
    ).toEqual([BLOCKING_RULE]);
  });

  it('reports a Spring Data repository call but not a suspending or reactive one', () => {
    const repository = klass('Orders', { kind: 'interface', supers: ['CrudRepository'] });
    const imports = [
      ...IMPORTS,
      { path: 'org.springframework.data.repository.CrudRepository', all: false },
    ];
    const entry = call('findAll', { qualifier: 'orders', receiverType: 'Orders' });
    const declared = file({ imports, classes: [repository] });
    const rulesIn = (declaredIn: FileFacts[]) =>
      run(blockingFindings, [source({ calls: [entry], timeouts: [] }, { imports })], {
        declaredIn,
      }).map(({ rule }) => rule);

    expect(rulesIn([declared])).toEqual([BLOCKING_RULE]);
    expect(
      rulesIn([declared, file({ functions: [fn('findAll', { modifiers: ['suspend'] })] })]),
    ).toEqual([]);
    expect(
      rulesIn([declared, file({ functions: [fn('findAll', { returnType: 'Flow<Order>' })] })]),
    ).toEqual([]);
  });

  it('does not report a coroutine or reactive repository', () => {
    const imports = [
      ...IMPORTS,
      { path: 'org.springframework.data.repository.kotlin.CoroutineCrudRepository', all: false },
      { path: 'org.springframework.data.repository.reactive.ReactiveCrudRepository', all: false },
    ];
    const entry = call('findAll', { qualifier: 'orders', receiverType: 'Orders' });
    const rulesIn = (supers: string[]) =>
      run(blockingFindings, [source({ calls: [entry], timeouts: [] }, { imports })], {
        declaredIn: [file({ imports, classes: [klass('Orders', { kind: 'interface', supers })] })],
      });

    expect(rulesIn(['CoroutineCrudRepository'])).toEqual([]);
    expect(rulesIn(['ReactiveCrudRepository'])).toEqual([]);
  });
});

describe('timeout blocks without a suspension point in Kotlin', () => {
  it('reports a withTimeout block that only calls a blocking API and not the call twice', () => {
    const entry = filesCall();
    const findings = findingsFor({ calls: [entry], timeouts: [timeout([entry])] });

    expect(summary(findings)).toEqual([`${BLOCKING_TIMEOUT_RULE} Store.load.withTimeout 4`]);
    expect(findings[0]?.message).toBe(
      sourceRouted(timeoutMessage('withTimeout', 'Files.readString'), BLOCKING_TIMEOUT_RULE),
    );
  });

  it('reports a block that calls a plain function of the project', () => {
    const plain = file({ functions: [fn('compute')] });
    const findings = findingsFor({ calls: [], timeouts: [timeout([call('compute')])] }, [plain]);

    expect(summary(findings)).toEqual([`${BLOCKING_TIMEOUT_RULE} Store.load.withTimeout 4`]);
  });

  it.each([
    ['a call that might suspend', timeout([filesCall(), call('fetch')])],
    ['a call that the project declares suspend', timeout([call('compute')])],
    ['isActive polled in the block', timeout([filesCall()], { references: ['isActive'] })],
    ['a loop over something that may suspend', timeout([filesCall()], { opaqueLoops: 1 })],
    ['a block that only calls standard functions', timeout([call('println')])],
  ])('does not report %s', (_name, entry) => {
    const suspending = file({ functions: [fn('compute', { modifiers: ['suspend'] })] });

    expect(findingsFor({ calls: [], timeouts: [entry] }, [suspending])).toEqual([]);
  });

  it('does not report in a file that does not import kotlinx.coroutines', () => {
    expect(
      findingsFor({ calls: [], timeouts: [timeout([filesCall()])] }, [], { imports: [FILES] }),
    ).toEqual([]);
  });
});

describe('blocking calls found by less usual evidence', () => {
  it('reports a JDBC statement call by the import of the file', () => {
    const imports = [...IMPORTS, { path: 'java.sql.Connection', all: false }];
    const entry = call('executeQuery', { qualifier: 'statement' });

    expect(
      findingsFor({ calls: [entry], timeouts: [] }, [], { imports }).map(({ message }) => message),
    ).toEqual([
      sourceRouted(
        blockingMessage('.executeQuery', 'the file imports java.sql.*', 'Store.load'),
        BLOCKING_RULE,
      ),
    ]);
  });

  it('names the file for a timeout outside any function and an unqualified blocking call', () => {
    const entry = call('readln', { owner: undefined, function: undefined, arguments: 0 });
    const outside = timeout([entry], { owner: undefined, function: undefined });
    const findings = findingsFor({ calls: [], timeouts: [outside] });

    expect(findings.map(({ symbol, message }) => [symbol, message])).toEqual([
      [
        'src/main/kotlin/demo/Sample.kt.withTimeout',
        sourceRouted(timeoutMessage('withTimeout', 'readln'), BLOCKING_TIMEOUT_RULE),
      ],
    ]);
  });
});
