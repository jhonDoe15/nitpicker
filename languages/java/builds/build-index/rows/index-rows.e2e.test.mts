import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { collectJavaFindings } from '../../../adapters/java-diff.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const maven = process.env['NITPICKER_MAVEN'];
const projectWith = useTempProjects('nitpicker-index-rows-e2e-');

const SHOP = 'lib/src/main/java/demo/Shop.java';
const RATE = 'lib/src/main/java/demo/Rate.java';
const RATES = 'lib/src/main/java/demo/Rates.java';
const SOURCES = {
  'lib/src/main/java/org/springframework/boot/context/properties/ConfigurationProperties.java':
    'package org.springframework.boot.context.properties;\n' +
    '@java.lang.annotation.Retention(java.lang.annotation.RetentionPolicy.RUNTIME)\n' +
    'public @interface ConfigurationProperties { String value(); }\n',
  [SHOP]:
    'package demo;\n' +
    'import org.springframework.boot.context.properties.ConfigurationProperties;\n' +
    '@ConfigurationProperties("shop")\n' +
    'public record Shop(\n    String currency,\n    int retryLimit) {}\n',
  'app/src/main/java/app/Prices.java':
    'package app;\npublic class Prices {\n' +
    '    public String currency(demo.Shop shop) { return shop.currency() + demo.Rates.vat(); }\n}\n',
  [RATE]: 'package demo;\npublic interface Rate {\n    int quote(int weight, String channel);\n}\n',
  'app/src/main/java/app/AirRate.java':
    'package app;\npublic class AirRate implements demo.Rate {\n' +
    '    public int quote(int weight, String channel) { return weight * new Prices().hashCode(); }\n' +
    '    public int twice(demo.Rate rate) { return rate.quote(2, "web"); }\n}\n',
  'app/src/main/java/app/Desk.java':
    'package app;\npublic class Desk {\n' +
    '    public static void main(String[] args) { System.out.println(new AirRate().twice(new AirRate())); }\n}\n',
  [RATES]:
    'package demo;\npublic class Rates {\n    public static int vat() { return 19; }\n' +
    '    public static int reducedVat() { return 7; }\n}\n',
};
const RULES = new Set(['unread-setting', 'unused-method', 'unread-parameter']);
const PARENT = '<groupId>demo</groupId><artifactId>demo</artifactId><version>1</version>';

function pom(body: string): string {
  return `<project xmlns="http://maven.apache.org/POM/4.0.0"><modelVersion>4.0.0</modelVersion>${body}</project>\n`;
}

function modulePom(artifact: string, dependencies: string): string {
  return pom(
    `<parent>${PARENT}</parent><artifactId>${artifact}</artifactId><dependencies>${dependencies}</dependencies>`,
  );
}

const BUILDS = {
  Gradle: {
    'settings.gradle': "include 'lib', 'app'\n",
    'build.gradle':
      "subprojects { apply plugin: 'java'; repositories { mavenCentral() } }\n" +
      "project(':app') { dependencies { implementation project(':lib') } }\n",
  },
  Maven: {
    'pom.xml': pom(
      `${PARENT}<packaging>pom</packaging>` +
        '<properties><maven.compiler.release>17</maven.compiler.release>' +
        '<project.build.sourceEncoding>UTF-8</project.build.sourceEncoding></properties>' +
        '<modules><module>lib</module><module>app</module></modules>',
    ),
    'lib/pom.xml': modulePom('lib', ''),
    'app/pom.xml': modulePom(
      'app',
      '<dependency><groupId>demo</groupId><artifactId>lib</artifactId><version>1</version></dependency>',
    ),
  },
};

describe.skipIf(!enabled)('the findings of the build index', () => {
  it.each([
    ['Gradle', BUILDS.Gradle, { gradle }],
    ['Maven', BUILDS.Maven, { maven }],
  ])(
    'reach the findings of a %s run',
    (_name, build, tool) => {
      const root = projectWith({ ...SOURCES, ...build });
      const findings = collectJavaFindings(root, { ...tool, policy: { quick: true } });
      const whole = findings.filter(({ rule }) => RULES.has(rule));

      expect(whole.map(({ symbol, path, location }) => [symbol, path, location])).toEqual([
        ['demo.Shop#retryLimit', SHOP, { line: 6 }],
        ['demo.Rate#quote(int, String):channel', RATE, { line: 3 }],
        ['demo.Rates#reducedVat()', RATES, { line: 4 }],
      ]);
    },
    180_000,
  );
});
