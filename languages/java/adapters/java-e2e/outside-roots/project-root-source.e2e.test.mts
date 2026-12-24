import { beforeAll, describe, expect, it } from 'vitest';
import { temporaryProjectMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { collectJavaReport } from '../../java-diff.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const maven = process.env['NITPICKER_MAVEN'];
const project = temporaryProjectMaker('nitpicker-project-root-source-');
const ORDERS = 'demo/Orders.java';
const LOOSE = 'Main.java';
const EMPTY_TEST = 'tests/demo/EmptyTest.java';

const SOURCES: Readonly<Record<string, string>> = {
  [ORDERS]:
    'package demo;\n\npublic final class Orders {\n  private int unused;\n\n  private Orders() {}\n\n' +
    '  public static int twice(int value) {\n    return value * 2;\n  }\n}\n',
  [LOOSE]:
    'public class Main {\n  private int number;\n\n  public static void main(String[] args) {}\n}\n',
  [EMPTY_TEST]: 'package demo;\n\nclass EmptyTest {\n  void helper() {}\n}\n',
  'tests/demo/OrdersTest.java':
    'package demo;\n\nimport static org.junit.jupiter.api.Assertions.assertEquals;\n\n' +
    'import org.junit.jupiter.api.Test;\n\nclass OrdersTest {\n  @Test\n  void doubles() {\n' +
    '    assertEquals(4, Orders.twice(2));\n  }\n}\n',
};
const GRADLE_BUILD: Readonly<Record<string, string>> = {
  'settings.gradle': "rootProject.name = 'flat'\n",
  'build.gradle': `plugins { id 'java' }
repositories { mavenCentral() }
sourceSets {
  main { java { srcDirs = ['.']; exclude 'tests/**' } }
  test { java { srcDirs = ['tests'] } }
}
dependencies {
  testImplementation 'org.junit.jupiter:junit-jupiter:5.10.2'
  testRuntimeOnly 'org.junit.platform:junit-platform-launcher'
}
test { useJUnitPlatform() }
`,
};
const MAVEN_BUILD: Readonly<Record<string, string>> = {
  'pom.xml': `<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <groupId>demo</groupId>
  <artifactId>flat</artifactId>
  <version>1</version>
  <properties>
    <maven.compiler.release>17</maven.compiler.release>
    <project.build.sourceEncoding>UTF-8</project.build.sourceEncoding>
  </properties>
  <dependencies>
    <dependency>
      <groupId>org.junit.jupiter</groupId>
      <artifactId>junit-jupiter</artifactId>
      <version>5.10.2</version>
      <scope>test</scope>
    </dependency>
  </dependencies>
  <build>
    <sourceDirectory>.</sourceDirectory>
    <testSourceDirectory>tests</testSourceDirectory>
    <plugins>
      <plugin>
        <artifactId>maven-compiler-plugin</artifactId>
        <version>3.13.0</version>
        <configuration><excludes><exclude>tests/**</exclude></excludes></configuration>
      </plugin>
    </plugins>
  </build>
</project>
`,
};
const BUILDS = [
  { name: 'Gradle', files: GRADLE_BUILD, tool: { gradle } },
  { name: 'Maven', files: MAVEN_BUILD, tool: { maven, environment: { ...process.env } } },
];

describe.skipIf(!enabled).each(BUILDS)(
  'a $name build whose source folder is the project folder',
  ({ files, tool }) => {
    let report: ReturnType<typeof collectJavaReport>;

    beforeAll(() => {
      report = collectJavaReport(project({ ...files, ...SOURCES }), {
        ...tool,
        policy: { preset: 'java' },
      });
    }, 300_000);

    function pathsWith(rule: string): string[] {
      return report.findings.filter((finding) => finding.rule === rule).map(({ path }) => path);
    }

    it('runs every tool, with no tool error', () => {
      expect(
        report.findings
          .filter(({ classification }) => classification === 'tool-error')
          .map(({ message }) => message),
      ).toEqual([]);
    });

    it('checks the sources under their own path', () => {
      expect(pathsWith('UnusedPrivateField')).toEqual([LOOSE, ORDERS]);
      expect(pathsWith('TestClassWithoutTestCases')).toEqual([EMPTY_TEST]);
      expect(pathsWith('test-only-export')).toEqual([ORDERS]);
      expect(
        report.findings.filter(({ path: file }) => /^\/|^\.\/|^build|^target/u.test(file)),
      ).toEqual([]);
    });
  },
);
