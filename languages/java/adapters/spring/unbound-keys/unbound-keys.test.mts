import { afterEach, describe, expect, it } from 'vitest';
import { judgedKey } from './unbound-keys.mts';
import { scratchProjects } from './test-support/unbound-project.mts';
import { MAIN_PROPERTIES, readSpringConfigFindings } from '../__tests__/spring-config-projects.mts';

const YAML = 'src/main/resources/application.yml';
const PROPERTIES = MAIN_PROPERTIES;

const projects = scratchProjects();
const { problemsIn } = projects;

afterEach(projects.remove);

describe('spring/unbound-property in configuration files', () => {
  it('reports a misspelled key under a group the metadata owns, with the nearest known key', () => {
    expect(
      problemsIn({
        [PROPERTIES]: [
          'spring.datasource.url=jdbc:h2:mem:shop',
          'spring.datasource.user=sa',
          'server.prot=8080',
          'spring.datasource.hikari.maximum-pool-sizes=4',
        ].join('\n'),
      }),
    ).toEqual([
      `${PROPERTIES}:2 spring.datasource.user binds to no property, so Spring ignores it; did you mean spring.datasource.username?`,
      `${PROPERTIES}:3 server.prot binds to no property, so Spring ignores it; did you mean server.port?`,
      `${PROPERTIES}:4 spring.datasource.hikari.maximum-pool-sizes binds to no property, so Spring ignores it; did you mean spring.datasource.hikari.maximum-pool-size?`,
    ]);
  });

  it('names the replacement of a key the metadata marks as removed, and accepts a deprecated one that still binds', () => {
    expect(
      problemsIn({
        [YAML]: [
          'spring:',
          '  redis:',
          '    host: cache',
          '    data:',
          '      user: app',
          'server.max-http-header-size: 8KB',
        ].join('\n'),
      }),
    ).toEqual([
      `${YAML}:3 spring.redis.host was removed from Spring Boot and binds to nothing; use spring.data.redis.host.`,
      `${YAML}:5 spring.redis.data.user binds to no property, so Spring ignores it; did you mean spring.data.redis.username?`,
    ]);
  });

  it('accepts relaxed spellings, list indexes, map entries and the keys Spring derives from endpoint ids', () => {
    expect(
      problemsIn({
        [PROPERTIES]: [
          'spring.datasource.hikari.maximumPoolSize=4',
          'SPRING_DATASOURCE_URL=jdbc:h2:mem:shop',
          'spring.jpa.open_in_view=false',
          'spring.profiles.active[0]=prod',
          'spring.jpa.properties.hibernate.format_sql=true',
          'logging.level.[org.hibernate.SQL]=debug',
          'management.endpoints.web.exposure.include=health,info',
          'management.endpoint.orders.access=read-only',
          'management.health.inventory.enabled=false',
        ].join('\n'),
      }),
    ).toEqual([]);
  });

  it('leaves keys under a prefix nobody describes alone, but reports a near miss of a known segment', () => {
    expect(
      problemsIn({
        [PROPERTIES]: [
          'acme.client.timeout=5s',
          'spring.output.ansi.console-available=true',
          'spring.datsource.url=jdbc:h2:mem:shop',
          'servers.port=1',
          'app.queue1.name=a',
        ].join('\n'),
      }),
    ).toEqual([
      `${PROPERTIES}:3 spring.datsource.url binds to no property, so Spring ignores it; did you mean spring.datasource.url?`,
    ]);
  });

  it('reads test resources and profile documents too', () => {
    expect(
      problemsIn({
        'src/test/resources/application-test.yml': 'server:\n  portt: 0\n',
        [YAML]: [
          'server:',
          '  port: 8080',
          '---',
          'spring.config.activate.on-profile: dev',
          'server.adress: ::1',
        ].join('\n'),
      }),
    ).toEqual([
      `${YAML}:5 server.adress binds to no property, so Spring ignores it; did you mean server.address?`,
      'src/test/resources/application-test.yml:2 server.portt binds to no property, so Spring ignores it; did you mean server.port?',
    ]);
  });

  it('runs only on Spring Boot projects', () => {
    const files = { [PROPERTIES]: 'server.prot=8080\n' };
    expect(problemsIn(files, { jarName: 'spring-context-6.2.10.jar' })).toEqual([]);
    expect(problemsIn(files, { classpath: [] })).toEqual([]);
  });
});

describe('known keys from the project', () => {
  it('reads metadata the project declares itself and keys its code reads by name', () => {
    expect(
      problemsIn({
        'src/main/resources/META-INF/additional-spring-configuration-metadata.json': JSON.stringify(
          {
            properties: [{ name: 'server.tracing-header', type: 'java.lang.String' }],
          },
        ),
        'src/main/java/shop/Clock.java': [
          'class Clock {',
          `  @Value("\${server.zone:UTC}") String zone;`,
          '  String drift(Environment environment) { return environment.getProperty("server.drift"); }',
          '  String any(Environment environment, String name) { return environment.getProperty("server.extra." + name); }',
          '  Settings bound(Binder binder) { return binder.bind("server.custom", Settings.class).get(); }',
          '}',
        ].join('\n'),
        'src/main/kotlin/shop/Feature.kt': [
          '@ConditionalOnProperty(prefix = "server.feature", name = ["enabled", "mode"])',
          'class Feature',
          '@ConditionalOnProperty("server.legacy")',
          'class Legacy',
        ].join('\n'),
        'src/main/resources/logback-spring.xml':
          '<springProperty name="LEVEL" source="server.log-level"/>',
        [PROPERTIES]: [
          'server.tracing-header=x-trace',
          'server.zone=UTC',
          'server.drift=5s',
          'server.extra.anything=1',
          'server.custom.depth=2',
          'server.feature.enabled=true',
          'server.feature.mode=fast',
          'server.legacy=false',
          'server.log-level=info',
          `app.sql-dir=\${server.home}/sql`,
          'server.home=/opt',
          'server.unread=1',
        ].join('\n'),
      }),
    ).toEqual([
      `${PROPERTIES}:12 server.unread binds to no property, so Spring ignores it; use a key that the server properties define.`,
    ]);
  });

  it('reads keys passed as constants, and presence checks only for keys a test sets', () => {
    const store = [
      'class Store {',
      '  static final String OLD_PREFIX = "legacy.store.";',
      '  static final String PORT_KEY = "server.prot";',
      '  String drift(Environment environment) { return environment.getProperty(PORT_KEY); }',
      '  boolean migrated(Environment environment) {',
      '    return environment.containsProperty(OLD_PREFIX + "endpont");',
      '  }',
      '}',
    ].join('\n');
    const properties = [
      '@ConfigurationProperties("legacy.store")',
      'class StoreProperties { private String endpoint; }',
    ].join('\n');
    expect(
      problemsIn({
        'src/main/java/shop/Store.java': store,
        'src/main/java/shop/StoreProperties.java': properties,
        [PROPERTIES]: ['server.prot=8080', 'legacy.store.endpont=x'].join('\n'),
      }),
    ).toEqual([
      `${PROPERTIES}:2 legacy.store.endpont binds to no property, so Spring ignores it; did you mean legacy.store.endpoint?`,
    ]);
    expect(
      problemsIn({
        'src/main/java/shop/Store.java': store,
        'src/main/java/shop/StoreProperties.java': properties,
        'src/test/java/shop/StoreTest.java': [
          '@SpringBootTest(properties = "legacy.store.endpont=old")',
          'class StoreTest {}',
        ].join('\n'),
        [PROPERTIES]: 'server.prot=8080\n',
      }),
    ).toEqual([]);
  });

  it('resolves a qualified Kotlin const val, and ignores a lowercase local that holds a key', () => {
    expect(
      problemsIn({
        'src/main/kotlin/shop/Store.kt': [
          'class Store(private val environment: Environment) {',
          '  fun drift() = environment.getProperty(Keys.PORT)',
          '}',
          'object Keys { const val PORT = "server.prot" }',
        ].join('\n'),
        'src/main/java/shop/Reader.java': [
          'class Reader {',
          '  String read(Environment environment, String key) { return environment.getProperty(key); }',
          '  void other() { final String key = "server.adress"; }',
          '}',
        ].join('\n'),
        [PROPERTIES]: 'server.prot=8080\nserver.adress=::1\n',
      }),
    ).toEqual([
      `${PROPERTIES}:2 server.adress binds to no property, so Spring ignores it; did you mean server.address?`,
    ]);
  });

  it('reads a constant only from code, across lines, and ignores a dynamic presence check', () => {
    expect(
      problemsIn({
        'src/main/java/shop/Store.java': [
          'class Store {',
          '  static final String PREFIX = "server.";',
          '  String read(Environment environment) {',
          '    return environment.getProperty(PREFIX',
          '        + "prot");',
          '  }',
          '  Settings bound(Binder binder) { return binder.bind(PREFIX, Settings.class).get(); }',
          '}',
        ].join('\n'),
        [PROPERTIES]: 'server.prot=8080\n',
      }),
    ).toEqual([]);
    expect(
      problemsIn({
        'src/main/java/shop/Store.java': [
          'class Store {',
          '  static final String PREFIX = "server.";',
          '  String note = "getProperty(PREFIX)";',
          '  String dynamic(Environment environment, String name) {',
          '    return environment.containsProperty(PREFIX + name) ? "" : "";',
          '  }',
          '  static final String BAD = prefix() + "prot";',
          '  String unresolved(Environment environment) { return environment.getProperty(BAD); }',
          '}',
        ].join('\n'),
        [PROPERTIES]: 'server.prot=8080\n',
      }),
    ).toEqual([
      `${PROPERTIES}:1 server.prot binds to no property, so Spring ignores it; did you mean server.port?`,
    ]);
  });

  it('resolves interface constants, joined declarations and ternary arguments', () => {
    const problems = problemsIn({
      'src/main/java/shop/Keys.java': [
        'interface Keys {',
        '  String PORT = "server.prot";',
        '}',
        'class Parts {',
        '  static final String HOST = "server.adress";',
        '  static final String BASE = "spring.";',
        '  static final String URL = BASE + "datasource." +',
        '      "urll";',
        '}',
      ].join('\n'),
      'src/main/java/shop/Store.java': [
        'class Store {',
        '  Object read(Environment environment, boolean flag) {',
        '    environment.getProperty(Keys.PORT);',
        '    return environment.getProperty(flag ? Parts.HOST : Parts.URL);',
        '  }',
        '}',
      ].join('\n'),
      [PROPERTIES]: 'server.prot=1\nserver.adress=2\nspring.datasource.urll=3\n',
    });

    expect(problems).toEqual([]);
  });

  it('ignores a constant declared twice with different values', () => {
    expect(
      problemsIn({
        'src/main/java/shop/First.java': 'class First { static final String KEY = "server.prot"; }',
        'src/main/java/shop/Second.java': [
          'class Second {',
          '  static final String KEY = "server.adress";',
          '  Object read(Environment environment) { return environment.getProperty(KEY); }',
          '  Settings bound(Binder binder) { return binder.bind(KEY, Settings.class).get(); }',
          '  boolean has(Environment environment) { return environment.containsProperty(KEY); }',
          '}',
        ].join('\n'),
        [PROPERTIES]: 'server.port=1\n',
      }),
    ).toEqual([]);
  });

  it('exempts a key that code checks for by name, with or without a test configuration that writes it', () => {
    const main = {
      'src/main/java/shop/Reader.java':
        'class Reader { boolean has(Environment e) { return e.containsProperty("server.prot"); } }',
      [PROPERTIES]: 'server.prot=8080\n',
    };
    const test = { 'src/test/resources/application-test.properties': 'server.prot=1\n' };

    expect(problemsIn({ ...main, ...test })).toEqual([]);
    expect(problemsIn(main)).toEqual([]);
    expect(problemsIn({ ...main, 'src/main/java/shop/Reader.java': 'class Reader { }' })).toEqual([
      `${PROPERTIES}:1 server.prot binds to no property, so Spring ignores it; did you mean server.port?`,
    ]);
  });

  it('treats a read with a partly known key as open under its prefix', () => {
    const files = (read: string) => ({
      'src/main/java/shop/Store.java': [
        'class Store {',
        '  static final String PREFIX = "server.";',
        `  Object read(Environment environment, String name) { return ${read}; }`,
        '}',
      ].join('\n'),
      [PROPERTIES]: 'server.prot=8080\n',
    });

    expect(problemsIn(files('environment.getProperty(PREFIX + name)'))).toEqual([]);
    expect(problemsIn(files('environment.getProperty(name)'))).toEqual([
      `${PROPERTIES}:1 server.prot binds to no property, so Spring ignores it; did you mean server.port?`,
    ]);
  });

  it('treats a bind with a partly known key as open under its prefix and a fully dynamic one as nothing', () => {
    const files = (bind: string) => ({
      'src/main/java/shop/Store.java': [
        'class Store {',
        '  static final String PREFIX = "server.";',
        `  Settings bound(Binder binder, String name) { return ${bind}; }`,
        '}',
      ].join('\n'),
      [PROPERTIES]: 'server.prot=8080\n',
    });

    expect(problemsIn(files('binder.bind(PREFIX + name, Settings.class).get()'))).toEqual([]);
    expect(problemsIn(files('binder.bind(name, Settings.class).get()'))).toEqual([
      `${PROPERTIES}:1 server.prot binds to no property, so Spring ignores it; did you mean server.port?`,
    ]);
  });

  it('keeps reads that follow a non-ASCII literal, and ignores a constant inside a text block', () => {
    expect(
      problemsIn({
        'src/main/java/shop/Store.java': [
          'class A {',
          '  String s = "\u{1F600}\u{1F600}";',
          '  static final String K = "server.prot";',
          '  Object r(Environment e) { return e.getProperty(K); }',
          '}',
        ].join('\n'),
        [PROPERTIES]: 'server.prot=1\n',
      }),
    ).toEqual([]);
    expect(
      problemsIn({
        'src/main/java/shop/Store.java': [
          'class A {',
          '  String t = """',
          '    static final String K = "server.prot";',
          '    """;',
          '  Object r(Environment e) { return e.getProperty(K); }',
          '}',
        ].join('\n'),
        [PROPERTIES]: 'server.prot=1\n',
      }),
    ).toEqual([
      `${PROPERTIES}:1 server.prot binds to no property, so Spring ignores it; did you mean server.port?`,
    ]);
  });

  it('judges keys under a project properties class only for near misses of its members', () => {
    expect(
      problemsIn({
        'src/main/java/acme/AcmeProperties.java': [
          '@ConfigurationProperties("acme")',
          'class AcmeProperties { private String endpoint; }',
        ].join('\n'),
        'src/main/kotlin/acme/Reader.kt': [
          'class Reader(private val environment: Environment) {',
          '  fun url(name: String) = environment.getProperty("server.feeds.$name.url")',
          '}',
        ].join('\n'),
        [PROPERTIES]: [
          'acme.endpoint=x',
          'acme.security.token=bound-elsewhere',
          'acme.http.pool.size=4',
          'server.feeds.news.url=http://feeds',
          'acme.endpont=x',
        ].join('\n'),
      }),
    ).toEqual([
      `${PROPERTIES}:5 acme.endpont binds to no property, so Spring ignores it; did you mean acme.endpoint?`,
    ]);
  });
});

describe('judgedKey', () => {
  it('compares the relaxed key up to the first map-key bracket', () => {
    expect(judgedKey(' Spring.Data_Redis.host-Name ')).toBe('spring.dataredis.hostname');
    expect(judgedKey('logging.level.[org.hibernate.SQL]')).toBe('logging.level');
    expect(judgedKey('spring.profiles.active[1]')).toBe('spring.profiles.active');
    expect(judgedKey('server.servlet.context-parameters./x')).toBe(
      'server.servlet.contextparameters',
    );
  });
});

describe('readSpringConfigFindings', () => {
  it('reports unbound-property findings with the exception route and the relaxed key as identity', () => {
    const { root, jar } = projects.write({ [PROPERTIES]: 'server.prot=8080\n' });
    const allowedForm =
      'server.prot binds to no property, so Spring ignores it; did you mean server.port? ' +
      'Declare a key that code reads by name in META-INF/additional-spring-configuration-metadata.json.';
    expect(
      readSpringConfigFindings(root, { sourceRoots: ['src/main/java'], springClasspath: [jar] }),
    ).toEqual([
      {
        tool: 'spring',
        rule: 'unbound-property',
        path: PROPERTIES,
        identity: 'server.prot',
        message:
          `${allowedForm} If this is intended, add ` +
          '{"rule":"spring/unbound-property","paths":["src/main/resources/application.properties"],' +
          '"reason":"..."} to "exceptions" in nitpicker.config.json.',
        allowedForm,
        classification: 'enforceable',
        location: { line: 1 },
      },
    ]);
  });
});

describe('spring/unbound-property on removed and empty keys', () => {
  it('asks to remove a key with no replacement and skips a key that is only punctuation', () => {
    const metadata = {
      groups: ['shop'],
      properties: [{ name: 'shop.legacy', deprecation: { level: 'error' } }],
    };

    expect(
      problemsIn({ [PROPERTIES]: 'shop.legacy=1\n[x]=2\n' }, { metadata }).map((line) =>
        line.slice(PROPERTIES.length + 1),
      ),
    ).toEqual(['1 shop.legacy was removed from Spring Boot and binds to nothing; remove it.']);
  });
});
