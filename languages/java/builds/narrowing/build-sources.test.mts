import { describe, expect, it } from 'vitest';
import { temporaryProjectMaker } from '../../../../core/test-support/temporary-roots.mts';
import { readBuildRoots } from './build-sources.mts';
import { gradleTokens } from './gradle-script.mts';

const project = temporaryProjectMaker('nitpicker-build-sources-');
const DOLLAR = '$';

function rootsOf(files: Readonly<Record<string, string>>): string[] {
  return readBuildRoots(project(files), Object.keys(files));
}

const DEFAULTS = ['src/main/java', 'src/main/kotlin', 'src/test/java', 'src/test/kotlin'];

describe('the source roots a Gradle script declares', () => {
  it('are the defaults of main and test when it declares none, under the folder of the script', () => {
    expect(rootsOf({ 'build.gradle': '' })).toEqual(DEFAULTS);
    expect(rootsOf({ 'app/build.gradle.kts': 'plugins { java }' })).toEqual(
      DEFAULTS.map((root) => `app/${root}`),
    );
    expect(gradleTokens('')).toEqual([]);
  });

  it('replace a default with = and add to it with srcDir', () => {
    const script = [
      'sourceSets {',
      '  main { java { srcDirs = [\'gen\', "${projectDir}/extra"] } }',
      "  test { kotlin { srcDir 'more' } }",
      '}',
    ].join('\n');

    expect(rootsOf({ 'build.gradle': script })).toEqual([
      'gen',
      'extra',
      'src/main/kotlin',
      'src/test/java',
      'src/test/kotlin',
      'more',
    ]);
  });

  it('are read for a named set, from the root folder, without paths outside the project', () => {
    const script = [
      `sourceSets.named("it") { java.srcDir("${DOLLAR}{rootDir}/shared") }`,
      `sourceSets['perf'].java.srcDirs += ['../up', '/abs', "${DOLLAR}other/x", 'load']`,
      "sourceSets.main.resources.srcDir 'config'",
      "sourceSets.main.groovy.srcDir 'groovy'",
      "sourceSets.main.java.exclude 'x'",
    ].join('\n');

    expect(rootsOf({ 'app/build.gradle': script })).toEqual([
      ...DEFAULTS.map((root) => `app/${root}`),
      'app/src/it/java',
      'app/src/it/kotlin',
      'shared',
      'app/src/perf/java',
      'app/src/perf/kotlin',
      'app/load',
    ]);
  });
});

describe('the source roots declared after a slashy string with quotes', () => {
  it('are read as without it', () => {
    const script = [
      "def text = file('versions.yml').text",
      String.raw`def found = text =~ /(?m)^\s*${DOLLAR}{name}\s*:\s*'([^']+)'/`,
      "sourceSets { main { java { srcDirs = ['gradle'] } } }",
    ].join('\n');

    expect(rootsOf({ 'build.gradle': script })).toEqual([
      'gradle',
      'src/main/kotlin',
      'src/test/java',
      'src/test/kotlin',
    ]);
  });
});

describe('the source roots a POM declares', () => {
  it('are the declared directories and the ones the helper plugins add', () => {
    const pom = `<project>
      <build>
        <sourceDirectory>${DOLLAR}{project.basedir}/main</sourceDirectory>
        <plugins>
          <plugin>
            <artifactId>build-helper-maven-plugin</artifactId>
            <executions><execution><configuration>
              <sources><source>generated</source><source></source><source>../out</source></sources>
            </configuration></execution></executions>
          </plugin>
        </plugins>
        <pluginManagement><plugins>
          <plugin>
            <artifactId>kotlin-maven-plugin</artifactId>
            <configuration><sourceDirs><sourceDir>/abs</sourceDir></sourceDirs></configuration>
          </plugin>
          <plugin><configuration/></plugin>
        </plugins></pluginManagement>
      </build>
      <profiles>
        <profile>
          <activation><activeByDefault>true</activeByDefault></activation>
          <build><testSourceDirectory>profiled</testSourceDirectory></build>
        </profile>
        <profile><build><testSourceDirectory>unused</testSourceDirectory></build></profile>
      </profiles>
    </project>`;

    expect(rootsOf({ 'lib/pom.xml': pom })).toEqual([
      'lib/main',
      'lib/generated',
      'lib/profiled',
      'lib/generated',
    ]);
  });

  it('are the defaults at the root, and none for a file that is no readable POM', () => {
    expect(rootsOf({ 'pom.xml': '<project/>' })).toEqual(['src/main/java', 'src/test/java']);
    expect(rootsOf({ 'a/pom.xml': '<settings/>', 'b/pom.xml': '<project>' })).toEqual([]);
    expect(readBuildRoots(project({}), ['gone/pom.xml'])).toEqual([]);
    expect(readBuildRoots(project({}), ['gone/build.gradle'])).toEqual(
      DEFAULTS.map((root) => `gone/${root}`),
    );
  });
});
