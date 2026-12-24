import { spawnSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { INIT_SCRIPT } from '../../../../catalog/java-build.mts';
import { fieldOf, listOf, textOf } from '../../../../../../shared/values/readers.mts';
import { readPmdReport } from '../../../reporting/sarif/engine/pmd-engine-findings.mts';
import { readSarifReport } from '../../../reporting/sarif/sarif-reports.mts';
import { enabled, gradle } from '../../__tests__/spring-project.mts';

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

describe.skipIf(!enabled)('a Spring Boot application and its validation provider', () => {
  let root = '';

  beforeAll(() => {
    root = mkdtempSync(path.join(tmpdir(), 'nitpicker-provider-'));
    writeFileSync(path.join(root, 'settings.gradle'), "include 'checked', 'unchecked'\n");
    writeFileSync(path.join(root, 'build.gradle'), BUILD);
    for (const module of ['checked', 'unchecked']) {
      const sources = path.join(root, module, 'src/main/java/shop');
      mkdirSync(sources, { recursive: true });
      for (const name of ['Application.java', 'OrderController.java', 'OrderRequest.java']) {
        cpSync(path.join(SOURCES, name), path.join(sources, name));
      }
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
});
