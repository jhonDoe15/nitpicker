import { describe, expect, it } from 'vitest';
import { declaredJavaFormatter } from './java-formatter-detection.mts';
import { sourceWith } from './__tests__/convention-source.mts';
import { defined } from '../../builds/test-support/defined.mts';
import { SKIP_JAVADOC, SKIP_REFLOW } from './java-formatter-options.mts';

function detailed(
  files: Record<string, string>,
): ReturnType<typeof declaredJavaFormatter>['declared'] {
  return declaredJavaFormatter(sourceWith(files)).declared;
}

function declared(files: Record<string, string>): Record<string, unknown> | undefined {
  const found = detailed(files);
  return found === undefined
    ? undefined
    : Object.fromEntries(
        Object.entries(found).filter(([key]) => !['version', 'options'].includes(key)),
      );
}

function spotlessPom(java: string): string {
  return `<project><build><plugins><plugin><artifactId>spotless-maven-plugin</artifactId><configuration><java>${java}</java></configuration></plugin></plugins></build></project>`;
}

function fmtPom(configuration: string): string {
  return `<project><build><plugins><plugin><groupId>com.spotify.fmt</groupId><artifactId>fmt-maven-plugin</artifactId>${configuration}</plugin></plugins></build></project>`;
}

describe('declaredJavaFormatter', () => {
  it.each([
    [
      'Spotless googleJavaFormat in Gradle',
      'build.gradle',
      'spotless { java { googleJavaFormat() } }',
      { formatter: 'google', aosp: false },
    ],
    [
      'Spotless palantirJavaFormat in Kotlin DSL',
      'build.gradle.kts',
      'spotless { java { palantirJavaFormat("2.50.0") } }',
      { formatter: 'palantir', aosp: false },
    ],
    [
      'the palantir Gradle plugin',
      'build.gradle',
      "plugins { id 'com.palantir.java-format' version '2.50.0' }",
      { formatter: 'palantir', aosp: false },
    ],
    [
      'the version catalog',
      'gradle/libs.versions.toml',
      'gjf = "com.google.googlejavaformat:google-java-format:1.25.2"',
      { formatter: 'google', aosp: false },
    ],
    [
      'spotless-maven-plugin with googleJavaFormat',
      'pom.xml',
      spotlessPom('<googleJavaFormat/>'),
      { formatter: 'google', aosp: false },
    ],
    [
      'spotless-maven-plugin with palantirJavaFormat',
      'pom.xml',
      spotlessPom('<palantirJavaFormat/>'),
      { formatter: 'palantir', aosp: false },
    ],
    ['fmt-maven-plugin', 'pom.xml', fmtPom(''), { formatter: 'google', aosp: false }],
  ])('finds %s', (_name, file, text, expected) => {
    expect(declared({ [file]: text })).toEqual(expected);
  });

  it.each([
    ['Spotless eclipse() in Gradle', 'build.gradle', 'spotless { java { eclipse() } }'],
    ['Spotless prettier() in Kotlin DSL', 'build.gradle.kts', 'spotless { java { prettier() } }'],
    ['Spotless eclipse in Maven', 'pom.xml', spotlessPom('<eclipse><file>f.xml</file></eclipse>')],
    ['Spotless prettier in Maven', 'pom.xml', spotlessPom('<prettier/>')],
  ])('reads %s as no Java formatter', (_name, file, text) => {
    expect(declared({ [file]: text })).toEqual({ formatter: 'none', aosp: false });
  });

  it('ignores an eclipse() step outside the java block', () => {
    expect(
      declared({ 'build.gradle': 'spotless { groovy { greclipse() }\n kotlin { eclipse() } }' }),
    ).toBeUndefined();
  });

  it.each([
    ['googleJavaFormat().aosp()', 'spotless { java { googleJavaFormat().aosp() } }'],
    [
      "googleJavaFormat('1.25.2').style('AOSP')",
      "spotless { java { googleJavaFormat('1.25.2').style('AOSP') } }",
    ],
    [
      'aosp() after another step',
      'spotless { java { googleJavaFormat().reflowLongStrings().aosp() } }',
    ],
  ])('reads %s as google with four spaces', (_name, text) => {
    expect(declared({ 'build.gradle': text })).toEqual({ formatter: 'google', aosp: true });
  });

  it('reads the aosp style of the Maven plugins', () => {
    expect(
      declared({ 'pom.xml': fmtPom('<configuration><style>aosp</style></configuration>') }),
    ).toEqual({
      formatter: 'google',
      aosp: true,
    });
    expect(
      declared({
        'pom.xml': spotlessPom('<googleJavaFormat><style>AOSP</style></googleJavaFormat>'),
      }),
    ).toEqual({
      formatter: 'google',
      aosp: true,
    });
  });

  it('reads palantirJavaFormat with the GOOGLE or AOSP style as google', () => {
    expect(
      declared({ 'build.gradle': 'spotless { java { palantirJavaFormat().style("GOOGLE") } }' }),
    ).toEqual({
      formatter: 'google',
      aosp: false,
    });
    expect(
      declared({
        'build.gradle.kts': 'spotless { java { palantirJavaFormat("2.50.0").style(\'AOSP\') } }',
      }),
    ).toEqual({
      formatter: 'google',
      aosp: true,
    });
    expect(
      declared({
        'pom.xml': spotlessPom('<palantirJavaFormat><style>GOOGLE</style></palantirJavaFormat>'),
      }),
    ).toEqual({
      formatter: 'google',
      aosp: false,
    });
    expect(
      declared({
        'pom.xml': spotlessPom('<palantirJavaFormat><style>PALANTIR</style></palantirJavaFormat>'),
      }),
    ).toEqual({
      formatter: 'palantir',
      aosp: false,
    });
  });

  it('prefers palantir when both are named in one file and ignores comments', () => {
    const both = 'spotless { java { googleJavaFormat(); palantirJavaFormat() } }';
    const commented =
      '// googleJavaFormat()\n/* palantirJavaFormat() */\nspotless { java { eclipse() } }';

    expect(declared({ 'build.gradle': both })).toEqual({ formatter: 'palantir', aosp: false });
    expect(declared({ 'build.gradle': commented })).toEqual({ formatter: 'none', aosp: false });
    expect(
      declared({ 'pom.xml': spotlessPom('<!-- <palantirJavaFormat/> --><googleJavaFormat/>') }),
    ).toEqual({
      formatter: 'google',
      aosp: false,
    });
    expect(declared({})).toBeUndefined();
  });

  it('keeps a glob with /* in it from opening a comment that swallows the formatter', () => {
    const gradle = (before: string, after: string): string =>
      `spotless {\n java {\n ${before}\n googleJavaFormat()\n ${after}\n }\n}`;
    const groovy = gradle("target '**/*.java'", "targetExclude '**/*Test.java'");
    const kotlin = gradle('target("**/*.java")', 'targetExclude("**/*Test.java")');
    const pom = spotlessPom(
      '<includes><include>**/*.java</include></includes><googleJavaFormat/><excludes><exclude>**/*Test.java</exclude></excludes>',
    );

    expect(declared({ 'build.gradle': groovy })).toEqual({ formatter: 'google', aosp: false });
    expect(declared({ 'build.gradle.kts': kotlin })).toEqual({ formatter: 'google', aosp: false });
    expect(declared({ 'pom.xml': pom })).toEqual({ formatter: 'google', aosp: false });
  });

  it('keeps the rest of a line after a slashy string that holds //', () => {
    const script = String.raw`def url = /https:\/\//; spotless { java { googleJavaFormat() } }`;

    expect(declared({ 'build.gradle': script })).toEqual({ formatter: 'google', aosp: false });
  });

  it('keeps comment markers inside strings and strips real comments after them', () => {
    const text =
      "def a = '/* not a comment'\n// palantirJavaFormat()\nspotless { java { googleJavaFormat() } }\ndef b = '*/'";

    expect(declared({ 'build.gradle': text })).toEqual({ formatter: 'google', aosp: false });
    expect(
      declared({
        'gradle/libs.versions.toml':
          '# palantir-java-format\n[libraries]\ngjf = "google-java-format"',
      }),
    ).toEqual({
      formatter: 'google',
      aosp: false,
    });
  });

  it('reads module build files, buildSrc and build-logic convention plugins and module poms', () => {
    const palantir = 'spotless { java { palantirJavaFormat() } }';

    expect(declared({ 'services/api/build.gradle.kts': palantir })).toEqual({
      formatter: 'palantir',
      aosp: false,
    });
    expect(declared({ 'buildSrc/src/main/kotlin/java-conventions.gradle.kts': palantir })).toEqual({
      formatter: 'palantir',
      aosp: false,
    });
    expect(declared({ 'build-logic/convention/src/main/groovy/format.gradle': palantir })).toEqual({
      formatter: 'palantir',
      aosp: false,
    });
    expect(declared({ 'modules/core/pom.xml': spotlessPom('<palantirJavaFormat/>') })).toEqual({
      formatter: 'palantir',
      aosp: false,
    });
  });

  it('skips build and convention files in test source-sets, resources, fixtures, dependencies and build output', () => {
    const palantir = 'spotless { java { palantirJavaFormat() } }';

    expect(
      declared({
        'src/test/resources/project/build.gradle': palantir,
        'src/main/resources/project/build.gradle': palantir,
        'buildSrc/src/test/kotlin/FormatTest.kt': palantir,
        'buildSrc/src/testFixtures/kotlin/Helper.kt': palantir,
        'build-logic/src/dockerTest/projects/demo/build.gradle.kts': palantir,
        'build-logic/src/intTest/projects/demo/build.gradle': palantir,
        'build-logic/src/functionalTest/kotlin/PluginTest.kt': palantir,
        'build-logic/src/main/resources/template/build.gradle.kts': palantir,
        'fixture/demo/build.gradle': palantir,
        'fixtures/demo/build.gradle': palantir,
        '__fixtures__/demo/build.gradle': palantir,
        'testdata/demo/build.gradle': palantir,
        'test/demo/build.gradle': palantir,
        'tests/demo/build.gradle': palantir,
        '__tests__/demo/build.gradle': palantir,
        'testFixtures/demo/build.gradle': palantir,
        'node_modules/pkg/build.gradle': palantir,
        'build/tmp/build.gradle': palantir,
        'target/pom.xml': spotlessPom('<palantirJavaFormat/>'),
      }),
    ).toBeUndefined();
  });

  it('follows the most common declaration, and breaks a tie by the vote, then by preference', () => {
    const google = 'spotless { java { googleJavaFormat() } }';
    const palantir = 'spotless { java { palantirJavaFormat() } }';
    const tie = sourceWith({ 'a/build.gradle': google, 'b/build.gradle': palantir });

    expect(
      declared({ 'a/build.gradle': google, 'b/build.gradle': google, 'c/build.gradle': palantir }),
    ).toEqual({
      formatter: 'google',
      aosp: false,
    });
    expect(declaredJavaFormatter(tie, { google: 6, palantir: 4 })).toEqual({
      declared: { formatter: 'google', aosp: false, options: [SKIP_REFLOW] },
      notes: [
        'The build files declare google and palantir as often; checking google, which more Java files follow or a single build file prefers',
      ],
    });
    expect(declared({ 'a/build.gradle': google, 'b/build.gradle': palantir })).toEqual({
      formatter: 'palantir',
      aosp: false,
    });
  });

  it('ignores a pom plugin without an artifact id', () => {
    expect(
      declared({
        'pom.xml':
          '<project><build><plugins><plugin><groupId>g</groupId></plugin></plugins></build></project>',
      }),
    ).toBeUndefined();
  });

  it.each([
    [
      'a pre-commit hook that asks pretty-format-java for palantir',
      '.pre-commit-config.yaml',
      'hooks:\n  - id: pretty-format-java\n    args: [--palantir]\n',
      { formatter: 'palantir', aosp: false, outside: '.pre-commit-config.yaml' },
    ],
    [
      'an enabled google plugin in IntelliJ with the AOSP style',
      '.idea/google-java-format.xml',
      '<option name="enabled" value="true"/><option name="style" value="AOSP"/>',
      { formatter: 'google', aosp: true, outside: '.idea/google-java-format.xml' },
    ],
    [
      'an enabled google plugin in IntelliJ with the default style',
      '.idea/google-java-format.xml',
      '<option name="enabled" value="true"/>',
      { formatter: 'google', aosp: false, outside: '.idea/google-java-format.xml' },
    ],
    [
      'a disabled google plugin in IntelliJ',
      '.idea/google-java-format.xml',
      '<option/>',
      undefined,
    ],
  ])('reads %s', (_name, file, text, expected) => {
    expect(detailed({ [file]: text })).toEqual(expected);
  });

  it('skips a file it listed but cannot read', () => {
    const unreadable = { paths: () => ['.pre-commit-config.yaml'], readMany: () => new Map() };

    expect(declaredJavaFormatter(unreadable)).toEqual({ declared: undefined, notes: [] });
  });

  it('survives a pom that is not well-formed', () => {
    expect(declared({ 'pom.xml': '<project><plugin>' })).toBeUndefined();
  });
});

describe('declaredJavaFormatter notes', () => {
  it('says which pom it could not parse and why', () => {
    expect(declaredJavaFormatter(sourceWith({ 'pom.xml': '<project>' }))).toEqual({
      declared: undefined,
      notes: ['Could not read pom.xml: XML element <project> is not closed'],
    });
  });

  it('says how many build files it left out beyond its limit', () => {
    const files = Object.fromEntries(
      Array.from({ length: 203 }, (_, index) => [`m${String(index)}/build.gradle`, 'plugins {}']),
    );

    expect(declaredJavaFormatter(sourceWith(files)).notes).toEqual([
      'Read the first 200 build files and skipped 3 more',
    ]);
  });

  it.each([
    [
      'Spotless palantirJavaFormat with a version and formatJavadoc in Gradle',
      'build.gradle.kts',
      'spotless { java { palantirJavaFormat("2.90.0").formatJavadoc(true) } }',
      { formatter: 'palantir', version: '2.90.0', options: [SKIP_REFLOW] },
    ],
    [
      'Spotless palantirJavaFormat with defaults',
      'build.gradle',
      "spotless { java { palantirJavaFormat('2.50.0') } }",
      { formatter: 'palantir', version: '2.50.0', options: [SKIP_JAVADOC, SKIP_REFLOW] },
    ],
    [
      'Spotless googleJavaFormat with reflowLongStrings',
      'build.gradle.kts',
      'spotless { java { googleJavaFormat("1.25.2").reflowLongStrings() } }',
      { formatter: 'google', aosp: false, version: '1.25.2', options: [] },
    ],
    [
      'Spotless googleJavaFormat with formatJavadoc(false)',
      'build.gradle',
      "spotless { java { googleJavaFormat('1.25.2').aosp().formatJavadoc(false).reflowLongStrings(true) } }",
      { formatter: 'google', aosp: true, version: '1.25.2', options: [SKIP_JAVADOC] },
    ],
    [
      'Spotless googleJavaFormat without a version',
      'build.gradle',
      'spotless { java { googleJavaFormat() } }',
      { formatter: 'google', aosp: false, options: [SKIP_REFLOW] },
    ],
    [
      'spotless-maven-plugin palantirJavaFormat',
      'pom.xml',
      spotlessPom(
        '<palantirJavaFormat><version>2.90.0</version><formatJavadoc>true</formatJavadoc><reflowLongStrings>true</reflowLongStrings></palantirJavaFormat>',
      ),
      { formatter: 'palantir', version: '2.90.0', options: [] },
    ],
    [
      'spotless-maven-plugin googleJavaFormat',
      'pom.xml',
      spotlessPom(
        '<googleJavaFormat><version>1.17.0</version><style>AOSP</style></googleJavaFormat>',
      ),
      { formatter: 'google', aosp: true, version: '1.17.0', options: [SKIP_REFLOW] },
    ],
  ])('reads the version and options of %s', (_name, file, text, expected) => {
    expect(detailed({ [file]: text })).toEqual({ aosp: false, ...expected });
  });

  it.each([
    [
      'the palantir plugin',
      'build.gradle',
      "plugins { id 'com.palantir.java-format' version '2.50.0' }",
    ],
    [
      'a version catalog',
      'gradle/libs.versions.toml',
      'gjf = "com.google.googlejavaformat:google-java-format:1.25.2"',
    ],
    ['fmt-maven-plugin', 'pom.xml', fmtPom('')],
    [
      'a style that makes palantir google',
      'build.gradle',
      'spotless { java { palantirJavaFormat("2.50.0").style("GOOGLE") } }',
    ],
  ])('takes no version or options from %s', (_name, file, text) => {
    const found = defined(detailed({ [file]: text }));
    expect(found.version).toBeUndefined();
    expect(found.options).toBeUndefined();
  });

  it('ignores a version that is not a release number', () => {
    expect(
      detailed({
        'build.gradle': 'spotless { java { googleJavaFormat(libs.versions.gjf.get()) } }',
      }),
    ).toEqual({ formatter: 'google', aosp: false, options: [SKIP_REFLOW] });
    expect(
      defined(
        detailed({ 'build.gradle': "spotless { java { palantirJavaFormat('latest.release') } }" }),
      ).version,
    ).toBeUndefined();
  });
});
