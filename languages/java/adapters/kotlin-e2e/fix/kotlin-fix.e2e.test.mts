import { describe, expect, it } from 'vitest';
import { fixReport, useFixProject } from '../../../../../core/fix/test-support/fix-project.mts';
import type { FixRun, FixResult } from '../../../../../core/fix/test-support/fix-project.mts';
import { loadLanguages } from '../../../../../core/languages/language-table.mts';

await loadLanguages(['java']);

const enabled = process.env['NITPICKER_KOTLIN_E2E'] === '1';
const { fix } = useFixProject();

const SOURCES = 'src/main/kotlin/demo';
const GRADLE_BUILD = {
  'build.gradle.kts':
    'plugins { kotlin("jvm") version "2.0.21" }\nrepositories { mavenCentral() }\n',
  'settings.gradle.kts': 'rootProject.name = "demo"\n',
};
const MAVEN_BUILD = {
  'pom.xml':
    '<project xmlns="http://maven.apache.org/POM/4.0.0"><modelVersion>4.0.0</modelVersion>' +
    '<groupId>demo</groupId><artifactId>demo</artifactId><version>1</version></project>\n',
};
const FORMATTED = 'package demo\n\nclass Changed\n';
const FORMAT_TOOLS = new Set(['ktlint', 'ktfmt']);

type Formatter = 'ktlint' | 'ktfmt';

function messy(name: string, body = 'a+b'): string {
  return `package demo\n\nclass ${name} {\n    fun add( a:Int,b:Int ):Int { return ${body} }\n}\n`;
}

const FUNCTIONS = {
  ktlint: (body: string) =>
    `    fun add(\n        a: Int,\n        b: Int,\n    ): Int = ${body}\n`,
  ktfmt: (body: string) => `    fun add(a: Int, b: Int): Int {\n        return ${body}\n    }\n`,
};
const MESSY_ADD = (body: string) => `    fun add( a:Int,b:Int ):Int { return ${body} }\n`;

function formatted(name: string, formatter: Formatter): string {
  return `package demo\n\nclass ${name} {\n${FUNCTIONS[formatter]('a + b')}}\n`;
}

function legacy(add: string): string {
  return `package demo\n\nclass Legacy {\n${add}\n    fun mul(a: Int, b: Int): Int = a * b\n\n${MESSY_ADD('a-b').replace('add', 'sub')}}\n`;
}

const LEGACY_NOTES = {
  ktlint: `ktlint formatted only the code around your change in ${SOURCES}/Legacy.kt: the rest was already unformatted before your change`,
  ktfmt: `ktfmt left ${SOURCES}/Legacy.kt as is: already unformatted before your change`,
};

function windows(text: string): string {
  return text.replaceAll('\n', '\r\n');
}

function repository({
  build,
  formatter,
}: {
  build: Readonly<Record<string, string>>;
  formatter: Formatter;
}): FixRun {
  return {
    committed: {
      ...build,
      'nitpicker.config.json': `{ "preset": "kotlin", "kotlin": { "formatter": "${formatter}" } }\n`,
      '.editorconfig': 'root = true\n[*.kt]\nindent_size = 4\n',
      [`${SOURCES}/Changed.kt`]: FORMATTED,
      [`${SOURCES}/Legacy.kt`]: legacy(MESSY_ADD('a+b')),
      [`${SOURCES}/Unchanged.kt`]: messy('Unchanged'),
    },
    changed: {
      [`${SOURCES}/Changed.kt`]: messy('Changed'),
      [`${SOURCES}/Fresh.kt`]: messy('Fresh'),
      [`${SOURCES}/Legacy.kt`]: legacy(MESSY_ADD('a+b+1')),
      [`${SOURCES}/Windows.kt`]: windows(messy('Windows')),
      'tools/Script.kt': messy('Script'),
    },
  };
}

function gateFormatFindings(result: FixResult): string[] {
  return result
    .newFindings()
    .filter(({ tool }) => FORMAT_TOOLS.has(tool))
    .map(({ tool, rule, path: file }) => `${tool} ${rule} ${file}`);
}

function outcomeOf(result: FixResult) {
  return {
    exitCode: result.exitCode,
    report: fixReport(result.stdout),
    files: {
      changed: result.read(`${SOURCES}/Changed.kt`),
      fresh: result.read(`${SOURCES}/Fresh.kt`),
      legacy: result.read(`${SOURCES}/Legacy.kt`),
      windows: result.read(`${SOURCES}/Windows.kt`),
      unchanged: result.read(`${SOURCES}/Unchanged.kt`),
      outsideSourceSets: result.read('tools/Script.kt'),
    },
    base: result.baseSource(`${SOURCES}/Changed.kt`),
  };
}

function expectedOutcome(formatter: Formatter) {
  return {
    exitCode: 0,
    report: `Fixed files:
${SOURCES}/Changed.kt
${SOURCES}/Fresh.kt
${formatter === 'ktlint' ? `${SOURCES}/Legacy.kt\n` : ''}${SOURCES}/Windows.kt
Fix notes:
  ${formatter} rewrote ${SOURCES}/Changed.kt, ${SOURCES}/Fresh.kt, ${SOURCES}/Windows.kt
  ${LEGACY_NOTES[formatter]}
`,
    files: {
      changed: formatted('Changed', formatter),
      fresh: formatted('Fresh', formatter),
      legacy: legacy(formatter === 'ktlint' ? FUNCTIONS.ktlint('a + b + 1') : MESSY_ADD('a+b+1')),
      windows: windows(formatted('Windows', formatter)),
      unchanged: messy('Unchanged'),
      outsideSourceSets: messy('Script'),
    },
    base: FORMATTED,
  };
}

const SOURCE_RECIPES = {
  before:
    'package demo\n\nclass Rules {\n    fun validate(count: Int) {\n        if (count < 0) throw IllegalArgumentException("negative")\n        var total = count\n        println(total)\n    }\n}\n',
  after:
    'package demo\n\nclass Rules {\n    fun validate(count: Int) {\n        require(!(count < 0)) { "negative" }\n        val total = count\n        println(total)\n    }\n}\n',
};

function sourceRecipeRepository(build: Readonly<Record<string, string>>): FixRun {
  return {
    committed: {
      ...build,
      'nitpicker.config.json': '{ "preset": "kotlin", "kotlin": { "formatter": "ktlint" } }\n',
      '.editorconfig': 'root = true\n[*.kt]\nindent_size = 4\n',
      [`${SOURCES}/Seed.kt`]: FORMATTED,
    },
    changed: { [`${SOURCES}/Rules.kt`]: SOURCE_RECIPES.before },
  };
}

describe.skipIf(!enabled)('nitpicker --fix for Kotlin', () => {
  it.each<Formatter>(['ktlint', 'ktfmt'])(
    'formats the changed files of a Gradle project with %s, so the gate finds no format finding in them',
    async (formatter) => {
      const result = await fix({
        ...repository({ build: GRADLE_BUILD, formatter }),
        realAnalyzers: true,
      });

      expect(
        {
          ...outcomeOf(result),
          toolErrors: result.toolErrors(),
          gateFormatFindings: gateFormatFindings(result),
        },
        result.stdout + result.stderr,
      ).toEqual({
        ...expectedOutcome(formatter),
        exitCode: result.exitCode,
        toolErrors: [],
        gateFormatFindings: [],
      });
    },
  );
  it('formats the changed files of a Maven project with ktlint', async () => {
    const result = await fix(repository({ build: MAVEN_BUILD, formatter: 'ktlint' }));

    expect(outcomeOf(result), result.stdout + result.stderr).toEqual(expectedOutcome('ktlint'));
  });
  it.each([
    ['Gradle', GRADLE_BUILD, true],
    ['Maven', MAVEN_BUILD, false],
  ])(
    'rewrites the source of a %s project with the Kotlin recipes',
    async (_, build, realAnalyzers) => {
      const result = await fix({
        ...sourceRecipeRepository(build),
        ...(realAnalyzers && { realAnalyzers }),
      });

      expect(result.read(`${SOURCES}/Rules.kt`), result.stdout + result.stderr).toBe(
        SOURCE_RECIPES.after,
      );
      expect(result.toolErrors()).toEqual([]);
    },
  );
});
