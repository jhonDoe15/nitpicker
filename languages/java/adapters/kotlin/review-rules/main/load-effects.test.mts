import { describe, expect, it } from 'vitest';
import type { RuleFinding, SegmentFact } from '../test-support/facts.mts';
import { routeOf, routed, run } from '../test-support/facts.mts';
import type { Loose } from '../test-support/loose-facts.mts';
import {
  argument,
  callSegment,
  file,
  fn,
  klass,
  loaded,
  segment,
  testFile,
} from '../test-support/loose-facts.mts';
import { loadEffectFindings } from './load-effects.mts';

const imports = (...paths: string[]) =>
  paths.map((target) =>
    target.endsWith('.*')
      ? { path: target.slice(0, -2), all: true }
      : { path: target.split(' as ')[0], alias: target.split(' as ')[1], all: false },
  );
const call = (name: string, receiver: SegmentFact[] = [], overrides: Loose = {}) =>
  loaded(
    name,
    {},
    { receiver, text: `${receiver.map((s) => s.name).join('.')}.${name}()`, ...overrides },
  );
const args = (...texts: string[]) => texts.map((text) => argument(text));
const lines = (findings: RuleFinding[]) =>
  findings.map(({ symbol, location }) => `${symbol} ${String(location.line)}`);
const findingsOf = (overrides: Loose, options: Loose = {}) =>
  run(loadEffectFindings, [file(overrides)], options);
const expected = (callText: string, place: string) =>
  routed(
    [
      'Do this work in a function that main or the framework calls after startup',
      '(a @Bean method, an ApplicationRunner, a Ktor module) and pass the result in,',
      `or defer it with by lazy: \`${callText}\` runs while ${place},`,
      'so it connects, starts threads or touches files in whatever order classes load,',
      'and in every test that touches it. Constants, loggers, Regex and collections can stay,',
      'and the top-level code of a file with fun main is not checked.',
    ].join(' '),
    'ClassLoadEffect',
  );

describe('class-load effects in Kotlin: what is reported', () => {
  it('reports a JDBC connection opened by a top-level property, with the call, place and route', () => {
    const findings = findingsOf({
      imports: imports('java.sql.DriverManager'),
      loads: [
        call('getConnection', [segment('DriverManager')], {
          text: 'DriverManager.getConnection("jdbc:h2:mem:a", user)',
          context: { kind: 'file', owner: '', member: 'database' },
        }),
      ],
    });

    expect(lines(findings)).toEqual(['database 3']);
    expect(findings[0]?.message).toBe(
      expected('DriverManager.getConnection(...)', 'Sample.kt loads (in top-level database)'),
    );
    expect(routeOf(findings[0]?.message ?? '')).toBe(
      'If this is intended, add {"rule":"pmd/ClassLoadEffect","paths":["src/main/kotlin/demo/Sample.kt"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });

  it.each([
    [
      'an import alias',
      ['java.sql.DriverManager as Jdbc'],
      call('getConnection', [segment('Jdbc')]),
    ],
    [
      'a qualified name',
      [],
      call(
        'readString',
        ['java', 'nio', 'file', 'Files'].map((name) => segment(name)),
      ),
    ],
    ['a static import', ['java.nio.file.Files.readString'], call('readString')],
    ['a star import', ['java.nio.file.*'], call('exists', [segment('Files')])],
    [
      'a constructor',
      ['java.io.FileInputStream'],
      call('FileInputStream', [], { arguments: args('"a"') }),
    ],
    [
      'a socket that connects',
      ['java.net.Socket'],
      call('Socket', [], { arguments: args('"h"', '80') }),
    ],
    ['a file a constructor opens', ['java.io.File'], call('readText', [callSegment('File')])],
    ['a default import', [], call('start', [callSegment('ProcessBuilder', args('"git"'))])],
    [
      'a system property write',
      [],
      call('setProperty', [segment('System')], { arguments: args('"a"', '"b"') }),
    ],
    [
      'a factory chain',
      [],
      call('addShutdownHook', [segment('Runtime'), callSegment('getRuntime')]),
    ],
    [
      'a coroutine scope that launches',
      ['kotlinx.coroutines.CoroutineScope'],
      call('launch', [callSegment('CoroutineScope', args('Dispatchers.IO'))]),
    ],
    [
      'an imported exit',
      ['kotlin.system.exitProcess'],
      call('exitProcess', [], { arguments: args('1') }),
    ],
    [
      'a builder that is built',
      ['java.net.http.HttpClient'],
      call('send', [segment('HttpClient'), callSegment('newBuilder'), callSegment('build')]),
    ],
    [
      'a top-level timer written in full',
      [],
      call(
        'fixedRateTimer',
        ['kotlin', 'concurrent'].map((name) => segment(name)),
      ),
    ],
    [
      'an exit written in full',
      [],
      call(
        'exitProcess',
        ['kotlin', 'system'].map((name) => segment(name)),
      ),
    ],
    [
      'a time zone change written in full, which no import ban sees',
      [],
      call(
        'setDefault',
        ['java', 'util', 'TimeZone'].map((name) => segment(name)),
      ),
    ],
    ['a process pipeline', [], call('startPipeline', [segment('ProcessBuilder')])],
    [
      'a task the common pool runs',
      ['java.util.concurrent.ForkJoinPool'],
      call('submit', [segment('ForkJoinPool'), callSegment('commonPool')]),
    ],
    [
      'a task a scheduled pool schedules',
      ['java.util.concurrent.Executors'],
      call('schedule', [segment('Executors'), callSegment('newScheduledThreadPool')]),
    ],
    [
      'a task a single scheduled executor schedules',
      ['java.util.concurrent.Executors'],
      call('scheduleAtFixedRate', [
        segment('Executors'),
        callSegment('newSingleThreadScheduledExecutor'),
      ]),
    ],
  ])('reports %s', (_, paths, item) => {
    expect(findingsOf({ imports: imports(...paths), loads: [item] })).toHaveLength(1);
  });

  it('follows a property to the client it holds, through a declared type or a builder', () => {
    const bindings = [
      {
        name: 'pool',
        owner: 'Clients',
        local: false,
        init: [callSegment('HikariDataSource')],
      },
      { name: 'source', owner: 'Clients', local: false, type: 'DataSource' },
      {
        name: 'ok',
        owner: 'Clients',
        local: false,
        init: [segment('OkHttpClient'), callSegment('Builder'), callSegment('build')],
      },
    ];
    const context = { kind: 'object', owner: 'Clients', member: 'page' };
    const loads = [
      call('connection', [segment('source')], { call: false, context }),
      call('execute', [segment('ok'), callSegment('newCall')], { context }),
      call('connection', [segment('pool')], { call: false, context }),
      call('connection', [callSegment('load')], { call: false, context }),
    ];
    const findings = findingsOf({
      imports: imports(
        'javax.sql.DataSource',
        'okhttp3.OkHttpClient',
        'com.zaxxer.hikari.HikariDataSource',
      ),
      bindings,
      loads,
    });

    expect(lines(findings)).toEqual(['Clients.page 3', 'Clients.page 3', 'Clients.page 3']);
  });

  it.each([
    ['java.util.concurrent.Executor', 'execute'],
    ['java.util.concurrent.ScheduledExecutorService', 'scheduleAtFixedRate'],
    ['java.util.concurrent.ForkJoinPool', 'invoke'],
    ['okhttp3.Call', 'execute'],
    ['retrofit2.Call', 'enqueue'],
    ['org.apache.hc.client5.http.async.HttpAsyncClient', 'execute'],
    ['org.springframework.web.client.RestOperations', 'getForObject'],
  ])('follows a property declared as %s', (qualified, method) => {
    const context = { kind: 'object', owner: 'Jobs', member: 'init' };
    const type = qualified.split('.').at(-1);
    const findings = findingsOf({
      imports: imports(qualified),
      bindings: [{ name: 'jobs', owner: 'Jobs', local: false, type }],
      loads: [call(method, [segment('jobs')], { context, arguments: args('task') })],
    });

    expect(lines(findings)).toEqual(['Jobs.init 3']);
  });

  it.each([
    [{ kind: 'object', owner: 'Store', member: 'init' }, 'object Store loads (in init)'],
    [
      { kind: 'companion', owner: 'Repo.Companion', member: 'shared' },
      'the companion object of Repo loads (in shared)',
    ],
    [{ kind: 'enum', owner: 'Mode', member: 'FAST' }, 'enum class Mode loads (in FAST)'],
    [
      { kind: 'singleton', owner: 'Registry', member: 'connection' },
      'the companion object of Registry loads and creates a Registry (in connection)',
    ],
    [
      { kind: 'object', owner: 'Cfg', member: 'read()', site: 'text' },
      'object Cfg loads (in read(), which text calls)',
    ],
  ])('names the place that loads for %o', (context, place) => {
    const findings = findingsOf({
      imports: imports('java.sql.DriverManager'),
      loads: [call('getConnection', [segment('DriverManager')], { context })],
    });

    expect(findings[0]?.message).toBe(expected('DriverManager.getConnection()', place));
  });
});

describe('class-load effects in Kotlin: what is left alone', () => {
  it.each([
    ['a logger', ['java.util.logging.Logger'], call('getLogger', [segment('Logger')])],
    ['a regex', [], call('Regex', [], { arguments: args('"[a-z]"') })],
    ['a property read', [], call('getProperty', [segment('System')])],
    ['an environment read, which detekt owns', [], call('getenv', [segment('System')])],
    ['a thread start, which detekt owns', [], call('start', [callSegment('Thread')])],
    ['thread { }, which detekt owns', ['kotlin.concurrent.thread'], call('thread')],
    [
      'Runtime.exec, which detekt owns',
      [],
      call('exec', [segment('Runtime'), callSegment('getRuntime')]),
    ],
    ['a socket that does not connect yet', ['java.net.Socket'], call('Socket')],
    [
      'a pool without a configuration',
      ['com.zaxxer.hikari.HikariDataSource'],
      call('HikariDataSource'),
    ],
    [
      'a writer around a stream',
      ['java.io.PrintWriter'],
      call('PrintWriter', [], { arguments: args('out') }),
    ],
    [
      'a scanner of a text',
      ['java.util.Scanner'],
      call('Scanner', [], { arguments: args('text') }),
    ],
    ['an unknown receiver', [], call('readText', [segment('settings')])],
    ['a class without an import', [], call('getConnection', [segment('DriverManager')])],
    [
      'an imported time zone change, which detekt bans at the import',
      ['java.util.TimeZone'],
      call('setDefault', [segment('TimeZone')]),
    ],
  ])('leaves %s alone', (_, paths, item) => {
    expect(findingsOf({ imports: imports(...paths), loads: [item] })).toEqual([]);
  });

  it('prefers a class of the same package over a star import, as Kotlin does', () => {
    const own = file({ classes: [klass('Files')] });
    const findings = run(
      loadEffectFindings,
      [file({ imports: imports('java.nio.file.*'), loads: [call('exists', [segment('Files')])] })],
      { declaredIn: [own] },
    );

    expect(findings).toEqual([]);
  });

  it('skips the file with fun main and an object with a @JvmStatic main, but not a plain main', () => {
    const item = (context: Loose) => call('readString', [segment('Files')], { context });
    const loads = [
      item({ kind: 'file', owner: '', member: 'config' }),
      item({ kind: 'object', owner: 'Launcher', member: 'config' }),
      item({ kind: 'object', owner: 'Tool', member: 'config' }),
    ];
    const functions = [
      fn('main', { owner: 'Launcher', annotations: ['JvmStatic'] }),
      fn('main', { owner: 'Tool' }),
    ];
    const entryFile = { imports: imports('java.nio.file.Files'), loads, functions };

    expect(lines(findingsOf(entryFile))).toEqual(['config 3', 'Tool.config 3']);
    expect(lines(findingsOf({ ...entryFile, functions: [...functions, fn('main')] }))).toEqual([
      'Tool.config 3',
    ]);
  });

  it('reads production files only', () => {
    const loads = [call('getConnection', [segment('DriverManager')])];
    const tests = testFile({ imports: imports('java.sql.DriverManager'), loads });

    expect(run(loadEffectFindings, [tests])).toEqual([]);
  });
});

describe('class-load effects through less usual chains', () => {
  const binding = (name: string, overrides: Loose) => ({
    name,
    owner: '',
    local: false,
    ...overrides,
  });
  const made = (name: string, args: Loose[] = []) => callSegment(name, args);
  const nameless = (isCall: boolean): SegmentFact =>
    Object.assign(segment(''), { name: undefined, call: isCall });
  const found = (loads: unknown[], overrides: Loose = {}) =>
    lines(findingsOf({ imports: imports('java.io.File'), loads, ...overrides }));
  const value = ['value 3'];
  const onBinding = (method: string, chain: SegmentFact[], bindings: Loose[]) =>
    found([call(method, chain)], { bindings });

  it('follows a binding by a type written in full', () => {
    const bindings = [binding('target', { type: 'java.io.File' })];

    expect(onBinding('delete', [segment('target')], bindings)).toEqual(value);
  });

  it('gives up on a binding of a type the project declares', () => {
    const bindings = [binding('target', { type: 'Mystery' })];
    const classes = [klass('Mystery', { qualified: 'Mystery' })];

    expect(found([call('delete', [segment('target')])], { bindings, classes })).toEqual([]);
  });

  it('gives up after three aliases and on a binding without a value', () => {
    const chain = ['a', 'b', 'c'].map((name, index) =>
      binding(name, { init: [segment(['b', 'c', 'd'][index] ?? '')] }),
    );
    const last = binding('d', { init: [made('File')] });

    expect(onBinding('delete', [segment('a')], [...chain, last])).toEqual([]);
    expect(onBinding('delete', [segment('b')], [...chain.slice(1), last])).toEqual(value);
    expect(onBinding('delete', [segment('e')], [binding('e', {})])).toEqual([]);
  });

  it('gives up when bindings of one name differ', () => {
    const bindings = [
      binding('target', { init: [made('File')] }),
      binding('target', { type: 'String' }),
    ];

    expect(onBinding('delete', [segment('target')], bindings)).toEqual([]);
  });

  it('follows a qualified constructor inside a chain', () => {
    const chain = [segment('java'), segment('io'), made('File')];

    expect(found([call('delete', chain)], { imports: [] })).toEqual(value);
  });

  it('gives up on an unknown name, on segments without a name and after an opaque one', () => {
    const opaque: SegmentFact = Object.assign(segment(''), { opaque: true });

    expect(found([call('delete', [segment('other'), nameless(false)])])).toEqual([]);
    expect(found([call('delete', [nameless(true)])])).toEqual([]);
    expect(found([call('delete', [nameless(false)])])).toEqual([]);
    expect(found([call('delete', [made('File'), opaque])])).toEqual([]);
  });

  it('follows nested classes and factories of a static owner', () => {
    const bindings = imports('java.net.http.HttpClient', 'java.lang.Thread');
    const at = (chain: SegmentFact[], method: string) =>
      found([call(method, chain)], { imports: bindings });

    expect(at([segment('Thread'), made('ofVirtual')], 'start')).toEqual(value);
    expect(at([segment('Thread'), segment('Builder')], 'start')).toEqual([]);
    expect(at([segment('Thread'), made('Builder')], 'start')).toEqual(value);
    expect(at([segment('Thread'), segment('current')], 'start')).toEqual([]);
    expect(at([segment('Thread'), nameless(false)], 'start')).toEqual([]);
  });

  it('keeps the builder type until build', () => {
    const bindings = [binding('client', { type: 'HttpClient' })];
    const chain = [segment('client'), made('newBuilder'), made('version'), made('build')];

    expect(
      found([call('send', chain)], { bindings, imports: imports('java.net.http.HttpClient') }),
    ).toEqual(value);
  });

  it('loses the type after a member that makes nothing known', () => {
    const chain = [made('File'), made('foo'), segment('bar'), nameless(true), nameless(false)];

    expect(found([call('delete', chain)])).toEqual([]);
    expect(found([call('delete', [made('File'), nameless(true)])])).toEqual([]);
    expect(found([call('delete', [made('File'), nameless(false)])])).toEqual([]);
    expect(found([call('delete', [made('File'), segment('parentFile')])])).toEqual([]);
  });

  it('reads calls recorded without arguments', () => {
    const bare = (name: string, receiver: SegmentFact[] = []) =>
      call(name, receiver, { arguments: undefined });
    const writer = imports('java.io.PrintWriter');

    expect(found([bare('PrintWriter')], { imports: writer })).toEqual([]);
    expect(found([bare('delete', [made('File')])])).toEqual(value);
    expect(found([bare('exitProcess')], { imports: imports('kotlin.system.exitProcess') })).toEqual(
      value,
    );
  });

  it('reads nothing from a file without recorded loads or bindings', () => {
    expect(found([], { loads: undefined })).toEqual([]);
    expect(
      found([call('delete', [segment('target')])], { bindings: undefined, imports: [] }),
    ).toEqual([]);
  });
});
