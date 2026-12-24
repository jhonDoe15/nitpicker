import { expect, describe, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { collectJavaFindings } from '../../java-diff.mts';
import { summary } from '../test-support/test-only-modules.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const maven = process.env['NITPICKER_MAVEN'];
const projectWith = useTempProjects('nitpicker-class-use-e2e-');
const RULES = new Set(['duplicate-class', 'unused-class']);

function money(module: string): Readonly<Record<string, string>> {
  return {
    [`${module}/src/main/java/shop/Money.java`]: `package shop;\npublic class Money { public int cents() { return ${String(module.length)}; } }\n`,
  };
}

const SOURCES = {
  ...money('prices'),
  ...money('orders'),
  ...money('stub'),
  'prices/src/main/java/shop/price/Prices.java':
    'package shop.price;\npublic class Prices { public int net() { return new shop.Money().cents(); } }\n',
  'prices/src/main/java/shop/price/OldPrices.java':
    'package shop.price;\n\n/** Replaced by Prices. */\nclass OldPrices { int net() { return 1; } }\n',
  'orders/src/main/java/shop/order/Orders.java':
    'package shop.order;\npublic class Orders { public int total() { return new shop.Money().cents(); } }\n',
  'app/src/main/java/app/App.java':
    'package app;\npublic class App {\n  public static void main(String[] args) {\n' +
    '    System.exit(new shop.price.Prices().net() + new shop.order.Orders().total());\n  }\n}\n',
  'batch/src/main/java/batch/Batch.java':
    'package batch;\npublic class Batch {\n  public static void main(String[] args) {\n' +
    '    System.exit(new shop.price.Prices().net() + new shop.Money().cents());\n  }\n}\n',
};
const MODULES = ['app', 'batch', 'orders', 'prices', 'stub'];
const FOUND = [
  'orders/src/main/java/shop/Money.java:2 class:shop.Money',
  'prices/src/main/java/shop/price/OldPrices.java:4 class:shop.price.OldPrices',
];

function classUse(findings: ReturnType<typeof collectJavaFindings>): string[] {
  return summary(findings.filter(({ rule }) => RULES.has(rule))).toSorted();
}

function dependency(name: string, scope: string): string {
  return `<dependency><groupId>demo</groupId><artifactId>${name}</artifactId><version>1</version><scope>${scope}</scope></dependency>`;
}

function pom(name: string, dependencies: readonly string[]): string {
  return `<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <parent><groupId>demo</groupId><artifactId>demo</artifactId><version>1</version></parent>
  <artifactId>${name}</artifactId><dependencies>${dependencies.join('')}</dependencies>
</project>\n`;
}

describe.skipIf(!enabled)('unused and duplicate classes of a whole build', () => {
  it('are found by a Gradle run, and a compile-only copy is not', () => {
    const root = projectWith({
      ...SOURCES,
      'settings.gradle': `include ${MODULES.map((name) => `'${name}'`).join(', ')}\n`,
      'build.gradle': `subprojects { apply plugin: 'java'; repositories { mavenCentral() } }
project(':app') { dependencies { implementation project(':prices'), project(':orders') } }
project(':batch') { dependencies { implementation project(':prices'); compileOnly project(':stub') } }
`,
    });

    expect(classUse(collectJavaFindings(root, { gradle, policy: { quick: true } }))).toEqual(FOUND);
  }, 180_000);

  it('are found by a Maven run, and a provided copy is not', () => {
    const root = projectWith({
      ...SOURCES,
      'pom.xml': `<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <groupId>demo</groupId><artifactId>demo</artifactId><version>1</version><packaging>pom</packaging>
  <properties>
    <maven.compiler.release>17</maven.compiler.release>
    <project.build.sourceEncoding>UTF-8</project.build.sourceEncoding>
  </properties>
  <modules>${MODULES.map((name) => `<module>${name}</module>`).join('')}</modules>
</project>\n`,
      'app/pom.xml': pom('app', [dependency('prices', 'compile'), dependency('orders', 'compile')]),
      'batch/pom.xml': pom('batch', [
        dependency('prices', 'compile'),
        dependency('stub', 'provided'),
      ]),
      'orders/pom.xml': pom('orders', []),
      'prices/pom.xml': pom('prices', []),
      'stub/pom.xml': pom('stub', []),
    });

    expect(classUse(collectJavaFindings(root, { maven, policy: { quick: true } }))).toEqual(FOUND);
  }, 180_000);
});
