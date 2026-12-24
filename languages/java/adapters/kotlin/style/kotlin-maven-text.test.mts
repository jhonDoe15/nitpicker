import { describe, expect, it } from 'vitest';
import {
  declaredKtfmtStyle as untypedDeclaredKtfmtStyle,
  detectFormatter as untypedDetectFormatter,
  kotlinFilesFromSource as untypedKotlinFilesFromSource,
  kotlinFilesOf as untypedKotlinFilesOf,
  ktfmtStyle as untypedKtfmtStyle,
  mavenBuildFacts as untypedMavenBuildFacts,
} from './kotlin-build-text.mts';
import { mavenFormatters as untypedMavenFormatters } from './kotlin-maven-text.mts';

const mavenFormatters: (pom: string | undefined) => unknown[] = untypedMavenFormatters;
const ktfmtStyle: (input: { declared: string; conventions: Record<string, string> }) => string =
  untypedKtfmtStyle;

function detectFormatter(files: unknown): unknown {
  return Reflect.apply(untypedDetectFormatter, undefined, [files]);
}

function declaredKtfmtStyle(files: unknown): unknown {
  return Reflect.apply(untypedDeclaredKtfmtStyle, undefined, [files]);
}

function mavenBuildFacts(files: unknown, configured?: string): unknown {
  return Reflect.apply(untypedMavenBuildFacts, undefined, [files, configured]);
}

const SPOTLESS = ['com.diffplug.spotless', 'spotless-maven-plugin'] as const;
const GANTSIGN = ['com.github.gantsign.maven', 'ktlint-maven-plugin'] as const;
const EXEC = ['org.codehaus.mojo', 'exec-maven-plugin'] as const;

function pom(plugins: string, extra = '') {
  return `<project><artifactId>demo</artifactId>${extra}<build><plugins>${plugins}</plugins></build></project>`;
}

function plugin([groupId, artifactId]: readonly [string, string], configuration = '') {
  return `<plugin><groupId>${groupId}</groupId><artifactId>${artifactId}</artifactId><configuration>${configuration}</configuration></plugin>`;
}

function spotlessKotlin(steps: string, java = '') {
  return plugin(SPOTLESS, `${java}<kotlin>${steps}</kotlin>`);
}

const facts = (text: string): unknown => untypedKotlinFilesOf('/nowhere', text);

describe('the formatter a Maven build declares', () => {
  it('is named only by the coordinates of a known plugin', () => {
    expect(mavenFormatters(pom(plugin(GANTSIGN)))).toEqual([
      { formatter: 'ktlint', via: 'plugin' },
    ]);
    expect(mavenFormatters(pom(plugin(EXEC, '<executable>ktfmt</executable>')))).toEqual([]);
    expect(mavenFormatters(pom(plugin(['org.example', 'my-ktlint-helper'])))).toEqual([]);
    expect(
      mavenFormatters(pom(plugin(['org.apache.maven.plugins', 'maven-compiler-plugin']))),
    ).toEqual([]);
  });

  it('reads the ktfmt and ktlint steps of Spotless for Kotlin and ignores the Java steps', () => {
    const java = '<java><googleJavaFormat><style>GOOGLE</style></googleJavaFormat></java>';

    expect(mavenFormatters(pom(spotlessKotlin('<ktfmt/>', java)))).toEqual([
      { formatter: 'ktfmt', style: undefined, via: 'spotless' },
    ]);
    expect(
      mavenFormatters(pom(spotlessKotlin('<ktfmt><style>DROPBOX</style></ktfmt>', java))),
    ).toEqual([{ formatter: 'ktfmt', style: 'kotlinlang', via: 'spotless' }]);
    expect(mavenFormatters(pom(spotlessKotlin('<ktlint/>')))).toEqual([
      { formatter: 'ktlint', style: undefined, via: 'spotless' },
    ]);
    expect(mavenFormatters(pom(plugin(SPOTLESS, '<java><googleJavaFormat/></java>')))).toEqual([]);
  });

  it('does not mistake a name, a dependency or a comment for a formatter', () => {
    const named = pom(
      '<!-- ktlint is configured elsewhere -->',
      '<name>ktlint-rules</name><dependencies><dependency><artifactId>ktfmt</artifactId></dependency></dependencies>',
    );

    expect(mavenFormatters(named)).toEqual([]);
    expect(mavenFormatters(undefined)).toEqual([]);
    expect(mavenFormatters('<project/>')).toEqual([]);
  });

  it('reads no declaration from a pom that is not well formed', () => {
    const broken =
      '<project><build><plugins><plugin><artifactId>x</plugin></plugins></build></project>';

    expect(mavenFormatters(broken)).toEqual([]);
  });

  it('reads every project of an effective POM that lists the whole reactor', () => {
    const reactor = `<projects>${pom('')}${pom(spotlessKotlin('<ktfmt/>'))}</projects>`;

    expect(mavenFormatters(reactor)).toEqual([
      { formatter: 'ktfmt', style: undefined, via: 'spotless' },
    ]);
  });
});

describe('the Kotlin facts of a Maven build', () => {
  it('picks ktlint over ktfmt and follows the ktfmt style of the ktfmt declaration only', () => {
    const java = '<java><googleJavaFormat><style>GOOGLE</style></googleJavaFormat></java>';
    const ktfmt = pom(spotlessKotlin('<ktfmt><style>KOTLINLANG</style></ktfmt>', java));

    expect(detectFormatter(facts(ktfmt))).toBe('ktfmt');
    expect(declaredKtfmtStyle(facts(ktfmt))).toBe('kotlinlang');
    expect(ktfmtStyle({ declared: 'kotlinlang', conventions: {} })).toBe('kotlinlang');
    expect(detectFormatter(facts(pom(plugin(GANTSIGN) + spotlessKotlin('<ktfmt/>'))))).toBe(
      'ktlint',
    );
  });

  it('detects no formatter from a project that only carries the word', () => {
    expect(detectFormatter(facts(pom('', '<name>ktlint-rules</name>')))).toBe('none');
  });

  it('is handed on as one record that names the build and the declared style', () => {
    const ktfmt = pom(spotlessKotlin('<ktfmt><style>GOOGLE</style></ktfmt>'));

    expect(mavenBuildFacts(facts(ktfmt))).toEqual({
      formatter: 'ktfmt',
      build: 'maven',
      ktfmtStyle: 'google',
    });
    expect(mavenBuildFacts(facts(pom('')), 'ktlint')).toEqual({
      formatter: 'ktlint',
      build: 'maven',
    });
  });
});

describe('the Gradle build text', () => {
  it('drops a kotlinGradle block together with the blocks nested in it', () => {
    const build = 'A()\nkotlinGradle { target(); kotlinGradle { ktfmt() } }\nB()';
    const readMany = () => new Map([['build.gradle.kts', build]]);
    const files: unknown = Reflect.apply(untypedKotlinFilesFromSource, undefined, [{ readMany }]);
    expect(files).toEqual({ build: '\na()\n\nb()\n\n\n', formatters: [], editorconfig: '' });
  });

  it.each([
    ['artifact', '<plugin><groupId>com.diffplug.spotless</groupId></plugin>'],
    ['group', '<plugin><artifactId>spotless-maven-plugin</artifactId></plugin>'],
  ])('ignores a Maven plugin that names no %s', (_part, declared) => {
    expect(mavenFormatters(pom(declared))).toEqual([]);
  });
});
