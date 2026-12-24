import { describe, expect, it } from 'vitest';
import { loadCheckJava, spawnedLoadCheck } from './pmd-load-check.mts';

const javaHome = process.env['JAVA_HOME'] ?? '';

describe.skipIf(javaHome === '')('the PMD ruleset load check', () => {
  it("starts the JDK's own java on this system", () => {
    const { status, stderr } = spawnedLoadCheck(loadCheckJava(javaHome), ['-version']);

    expect(stderr.split('\n').some((line) => /^\S+ version "\d+[^"]*"/u.test(line))).toBe(true);
    expect(status).toBe(0);
  });
});
