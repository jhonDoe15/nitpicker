import { spawnSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { INIT_SCRIPT } from '../../../../catalog/java-build.mts';
import { fieldOf, listOf, textOf } from '../../../../../../shared/values/readers.mts';
import { readPmdReport } from '../../../reporting/sarif/engine/pmd-engine-findings.mts';
import { readSarifReport } from '../../../reporting/sarif/sarif-reports.mts';
import { collectJavaFindings } from '../../../java-diff.mts';
import { enabled, gradle, maven } from '../../__tests__/spring-project.mts';

const RULE = 'ValidationProviderMissing';
const SOURCES = path.resolve(
  import.meta.dirname,
  '../../../../../../engine/tests/fixtures/validationprovider',
);
const BUILD = `
plugins { id 'java' }
subprojects {
  apply plugin: 'java'
  repositories { mavenCentral() }
  dependencies {
    implementation platform('org.springframework.boot:spring-boot-dependencies:3.5.5')
    implementation 'org.springframework.boot:spring-boot-starter-web'
    implementation 'jakarta.validation:jakarta.validation-api'
  }
}
project(':checked') {
  dependencies { runtimeOnly 'org.hibernate.validator:hibernate-validator' }
}
`;

const PROVIDER = `<dependency>
      <groupId>org.hibernate.validator</groupId>
      <artifactId>hibernate-validator</artifactId>
      <scope>runtime</scope>
    </dependency>`;
const POM = `<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <parent>
    <groupId>org.springframework.boot</groupId>
    <artifactId>spring-boot-starter-parent</artifactId>
    <version>3.5.5</version>
    <relativePath/>
  </parent>
  <groupId>shop</groupId>
  <artifactId>shop</artifactId>
  <version>1</version>
  <dependencies>
    <dependency><groupId>org.springframework.boot</groupId><artifactId>spring-boot-starter-web</artifactId></dependency>
    <dependency><groupId>jakarta.validation</groupId><artifactId>jakarta.validation-api</artifactId></dependency>
    MORE
  </dependencies>
</project>
`;

function addSources(module: string): void {
  const sources = path.join(module, 'src/main/java/shop');
  mkdirSync(sources, { recursive: true });
  for (const name of ['Application.java', 'OrderController.java', 'OrderRequest.java']) {
    cpSync(path.join(SOURCES, name), path.join(sources, name));
  }
}

describe.skipIf(!enabled)('a Spring Boot application and its validation provider', () => {
  let root: string;

  beforeAll(() => {
    root = mkdtempSync(path.join(tmpdir(), 'nitpicker-provider-'));
    writeFileSync(path.join(root, 'settings.gradle'), "include 'checked', 'unchecked'\n");
    writeFileSync(path.join(root, 'build.gradle'), BUILD);
    for (const module of ['checked', 'unchecked']) {
      addSources(path.join(root, module));
    }
    const result = spawnSync(
      gradle,
      ['--console=plain', '--quiet', '-I', INIT_SCRIPT, 'nitpickerPmd'],
      { cwd: root, encoding: 'utf8', timeout: 180_000 },
    );
    if (result.status !== 0) {
      throw new Error(`Gradle failed: ${result.stderr}`);
    }
  }, 300_000);

  afterAll(() => {
    rmSync(root, { recursive: true, force: true });
  });

  function reported(module: string): string[] {
    const report = readPmdReport(path.join(root, module, 'build/nitpicker'), readSarifReport);
    return listOf(fieldOf(listOf(fieldOf(report, 'runs'))[0], 'results'))
      .map((result) => textOf(fieldOf(result, 'ruleId')))
      .filter((rule) => rule === RULE);
  }

  it('reports the application without a provider and accepts a runtime-only one', () => {
    expect(reported('unchecked')).toEqual([RULE]);
    expect(reported('checked')).toEqual([]);
  });

  it.each([
    { more: '', expected: [RULE] },
    { more: PROVIDER, expected: [] },
  ])(
    'reads the runtime scope of a Maven build: $expected',
    ({ more, expected }) => {
      const project = mkdtempSync(path.join(root, 'maven-'));
      writeFileSync(path.join(project, 'pom.xml'), POM.replace('MORE', more));
      addSources(project);

      const rules = collectJavaFindings(project, { maven, policy: {} }).map(({ rule }) => rule);

      expect(rules.filter((rule) => rule === RULE)).toEqual(expected);
    },
    180_000,
  );
});
