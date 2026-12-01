import { cpSync, existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { collectJavaFindings } from '../../../java-diff.mts';
import type { JavaFinding } from '../../../typed/java-values.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const fixture = path.resolve(import.meta.dirname, '../../../fixtures/gradle-project');
const LEGACY_DATE = `package demo;

public class Stamp {
    public long millis() {
        return new java.util.Date().getTime();
    }
}
`;

const BRANCHY = `package demo;

public class Branchy {
    public int score(int n) {
        int total = 0;
${'        if (n > 0) {\n            total++;\n        }\n'.repeat(15)}        return total;
    }
}
`;

describe.skipIf(!enabled)('Java preset quick run on a Gradle build', () => {
  let root: string;
  let findings: readonly JavaFinding[];
  beforeAll(() => {
    root = mkdtempSync(path.join(tmpdir(), 'nitpicker-java-quick-e2e-'));
    cpSync(fixture, root, { recursive: true });
    writeFileSync(path.join(root, 'src/main/java/demo/Stamp.java'), LEGACY_DATE);
    writeFileSync(path.join(root, 'src/main/java/demo/Branchy.java'), BRANCHY);
    findings = collectJavaFindings(root, { gradle, policy: { quick: true } });
  }, 300_000);
  afterAll(() => {
    rmSync(root, { recursive: true, force: true });
  });
  it('runs the static analysis and the ArchUnit rules without the tests, coverage or mutation', () => {
    const tools = new Set(findings.map(({ tool }) => tool));

    expect(tools.has('coupling')).toBe(true);
    expect(tools.has('test-runtime')).toBe(true);
    expect(
      findings
        .filter(({ tool }) => ['archunit', 'pit', 'jacoco', 'crap'].includes(tool))
        .map(({ tool, rule, path: file }) => `${tool} ${rule} ${file}`),
    ).toEqual(['archunit no_classes_use_legacy_date src/main/java/demo/Stamp.java']);
    expect(existsSync(path.join(root, 'build/test-results/test'))).toBe(false);
    expect(existsSync(path.join(root, 'build/jacoco'))).toBe(false);
  });
  it('fails a method of cyclomatic complexity 16 with structure function-complexity-limit', () => {
    expect(
      findings
        .filter(({ rule }) => rule === 'function-complexity-limit')
        .map(({ tool, rule, path: file }) => `${tool} ${rule} ${file}`),
    ).toEqual(['structure function-complexity-limit src/main/java/demo/Branchy.java']);
  });
});
