import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { collectJavaFindings } from '../../../adapters/java-diff.mts';
import { reportsUnder } from '../session/test-support/report-parity.mts';

const BUILD_TIMEOUT_MS = 300_000;
const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const fixtures = path.resolve(import.meta.dirname, '../../../adapters/fixtures');
const MODULES = [
  ['guards-project', 'guards'],
  ['effects-project', 'effects'],
  ['guards-project', 'guards-again'],
] as const;
const SERVED_SCRIPTS = ['write-rules', 'tool-commands', 'gradle-guards', 'host-job'];
const DUPLICATE_REPORTS =
  /(?:^|\/)(?:jscpd(?:-renamed)?\/|(?:renamed-)?(?:kotlin-)?duplicates\.json$)/u;
const SERVED = /^served (?<script>[\w-]+)\.m[jt]s \w+ on \d+$/u;
const base = mkdtempSync(path.join(tmpdir(), 'nitpicker-node-calls-'));
const trace = path.join(base, 'trace.log');

type Run = { readonly reports: Record<string, string>; readonly findings: unknown };

afterAll(() => {
  rmSync(base, { recursive: true, force: true });
});

function project(): string {
  const root = path.join(base, 'java');
  mkdirSync(root);
  writeFileSync(
    path.join(root, 'settings.gradle'),
    `rootProject.name = 'calls'\n${MODULES.map(([, name]) => `include '${name}'\n`).join('')}`,
  );
  for (const [sources, name] of MODULES) {
    cpSync(path.join(fixtures, sources), path.join(root, name), { recursive: true });
    rmSync(path.join(root, name, 'settings.gradle'), { force: true });
  }
  return root;
}

function analyze(root: string, served: boolean): Run {
  const reportDirectory = path.join(root, 'reports');
  vi.stubEnv('NITPICKER_NODE_CALLS_OFF', served ? undefined : '1');
  vi.stubEnv('NITPICKER_NODE_CALLS_TRACE', served ? trace : undefined);
  try {
    const findings = collectJavaFindings(root, {
      gradle,
      policy: { quick: true, preset: 'java' },
      reportDirectory,
    });
    const reports = Object.fromEntries(
      Object.entries(reportsUnder(reportDirectory, root)).filter(
        ([name]) => !DUPLICATE_REPORTS.test(name),
      ),
    );
    return { reports, findings };
  } finally {
    vi.unstubAllEnvs();
    rmSync(reportDirectory, { recursive: true, force: true });
  }
}

function traceLines(): string[] {
  return existsSync(trace) ? readFileSync(trace, 'utf8').split('\n').filter(Boolean) : [];
}

describe.skipIf(!enabled)(
  'the Node helper calls of a Gradle build with three Java projects',
  () => {
    let root: string;
    let own: Run;
    let served: Run;

    beforeAll(() => {
      root = project();
      own = analyze(root, false);
    }, BUILD_TIMEOUT_MS);

    beforeAll(() => {
      served = analyze(root, true);
    }, BUILD_TIMEOUT_MS);

    it('write the reports of a process per call from a few long-lived processes', () => {
      const lines = traceLines();
      const scripts = new Set(lines.map((line) => SERVED.exec(line)?.groups?.['script']));
      const started = lines.filter((line) => line.startsWith('started ')).length;
      const calls = lines.filter((line) => SERVED.test(line)).length;

      expect(served.reports).toEqual(own.reports);
      expect(served.findings).toEqual(own.findings);
      expect(SERVED_SCRIPTS.filter((script) => !scripts.has(script))).toEqual([]);
      expect(started).toBeGreaterThan(0);
      expect(started * 2).toBeLessThan(calls);
    });
  },
);
