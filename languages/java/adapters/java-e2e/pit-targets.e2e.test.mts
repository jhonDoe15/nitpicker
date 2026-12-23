import { spawnSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { INIT_SCRIPT as INIT_SCRIPT_UNTYPED } from '../../catalog/java-build.mts';
import { GRADLE_STEP_TIMEOUT_MS } from '../test-support/gradle-e2e.mts';
import { textOf } from '../../../../shared/values/readers.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const INIT_SCRIPT: string = INIT_SCRIPT_UNTYPED;
const roots: string[] = [];

const SOURCES = {
  'src/main/java/org/Top.java': `package org;

public final class Top {
  public int next(int value) {
    return value + 1;
  }
}
`,
  'src/main/java/org/acme/calc/Calc.java': `package org.acme.calc;

public final class Calc {
  public int twice(int value) {
    return value * 2;
  }
}
`,
  'src/main/java/org/acme/text/Words.java': `package org.acme.text;

public final class Words {
  public boolean isEmpty(String text) {
    return text.isBlank();
  }
}
`,
  'src/test/java/org/acme/calc/CalcTest.java': `package org.acme.calc;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class CalcTest {
  @Test
  void doublesTheValue() {
    assertEquals(6, new Calc().twice(3));
  }
}
`,
};

function projectUnderOrg() {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-pit-org-'));
  roots.push(root);
  const fixture = path.resolve(import.meta.dirname, '../fixtures/gradle-project');
  for (const file of ['build.gradle', 'settings.gradle']) {
    cpSync(path.join(fixture, file), path.join(root, file));
  }
  for (const [file, text] of Object.entries(SOURCES)) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), text);
  }
  return root;
}

describe.skipIf(!enabled)('PIT targets', () => {
  afterAll(() => {
    spawnSync(gradle, ['--stop'], { stdio: 'ignore', timeout: GRADLE_STEP_TIMEOUT_MS });
    for (const root of roots.splice(0)) {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it.each(['includeTags("fast")', 'excludeTags("stress")'])(
    'preserves JUnit tag selection from test: %s',
    (selection) => {
      const root = projectUnderOrg();
      writeFileSync(
        path.join(root, 'build.gradle'),
        `${readFileSync(path.join(root, 'build.gradle'), 'utf8')}
 tasks.test { useJUnitPlatform { ${selection} } }
`,
      );
      writeFileSync(
        path.join(root, 'src/test/java/org/acme/calc/CalcTest.java'),
        `package org.acme.calc;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.fail;

import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

class CalcTest {
  @Test
  @Tag("fast")
  void doublesTheValue() {
    assertEquals(6, new Calc().twice(3));
  }

  @Test
  @Tag("stress")
  void needsTheStressEnvironment() {
    fail("this test must remain excluded from both the baseline and mutation tests");
  }
}
`,
      );
      const result = spawnSync(
        gradle,
        ['--console=plain', '--quiet', '-I', INIT_SCRIPT, 'test', 'nitpickerPit'],
        { cwd: root, encoding: 'utf8', timeout: GRADLE_STEP_TIMEOUT_MS },
      );

      expect(result.stderr).not.toContain('did not pass without mutation');
      expect(result.status, result.stderr).toBe(0);
      const report = readFileSync(path.join(root, 'build/nitpicker/pit/mutations.xml'), 'utf8');
      expect(report).toMatch(
        /status='KILLED'[\s\S]*?<mutatedClass>org\.acme\.calc\.Calc<\/mutatedClass>/u,
      );
      const killingTests = new Set(
        [...report.matchAll(/<killingTest>([^<]+)<\/killingTest>/gu)].map(([, name]) => name),
      );
      expect([...killingTests]).toEqual([
        'org.acme.calc.CalcTest.[engine:junit-jupiter]/[class:org.acme.calc.CalcTest]/[method:doublesTheValue()]',
      ]);
    },
    180_000,
  );

  it('mutates every class of a project rooted in org, which PIT refuses as org.*', () => {
    const root = projectUnderOrg();

    const result = spawnSync(
      gradle,
      ['--console=plain', '--quiet', '-I', INIT_SCRIPT, 'nitpickerPit'],
      { cwd: root, encoding: 'utf8', timeout: GRADLE_STEP_TIMEOUT_MS },
    );

    expect(result.stderr).not.toContain('PitHelpError');
    expect(result.status).toBe(0);
    const report = readFileSync(path.join(root, 'build/nitpicker/pit/mutations.xml'), 'utf8');
    const mutated = new Set(
      [...report.matchAll(/<mutatedClass>([^<]+)<\/mutatedClass>/gu)].map(([, name]) =>
        textOf(name),
      ),
    );
    expect([...mutated].sort()).toEqual(['org.Top', 'org.acme.calc.Calc', 'org.acme.text.Words']);
  }, 180_000);
});
