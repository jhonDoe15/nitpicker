import { describe, expect, it } from 'vitest';
import { loadCheckJava, spawnedLoadCheck } from './pmd-fallback.mts';

const javaHome = process.env['JAVA_HOME'] ?? '';

describe.skipIf(javaHome === '')('the PMD ruleset load check', () => {
  it("starts the JDK's own java on this system", () => {
    const { status, stderr } = spawnedLoadCheck(loadCheckJava(javaHome), ['-version']);

    expect(stderr).toMatch(/version "\d+/);
    expect(status).toBe(0);
  });
});
