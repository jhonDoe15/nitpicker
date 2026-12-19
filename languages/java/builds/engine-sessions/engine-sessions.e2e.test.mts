import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import {
  SESSION_STATS_VARIABLE,
  SESSIONS_VARIABLE,
} from '../../../../shared/engine/module/session/sessions-root.config.mts';
import { collectJavaFindings } from '../../adapters/java-diff.mts';
import {
  analyzedRun,
  gradleModulesProject,
  type ParityModules,
  type ParityRun,
} from '../host/session/test-support/parity-project.mts';
import {
  comparable,
  maven,
  twinProjects,
  useMavenPresetProject,
} from '../../maven/__tests__/maven-preset-project.mts';

const BUILD_TIMEOUT_MS = 300_000;
const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const engineOn = findEngine(process.env) !== undefined;
const MODULES: ParityModules = [
  ['guards-project', 'guards'],
  ['effects-project', 'effects'],
  ['guards-project', 'guards-again'],
];
const base = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-sessions-e2e-'));

useMavenPresetProject();

afterAll(() => {
  rmSync(base, { recursive: true, force: true });
});

function statsLines(directory: string): unknown[] {
  if (!existsSync(directory)) {
    return [];
  }
  return readdirSync(directory).flatMap((file) =>
    readFileSync(path.join(directory, file), 'utf8')
      .split('\n')
      .filter((line) => line.trim() !== '')
      .map((line): unknown => JSON.parse(line)),
  );
}

function servedUnits(lines: readonly unknown[]): number {
  return lines.filter(
    (line) => typeof line === 'object' && line !== null && 'unit' in line && 'status' in line,
  ).length;
}

function withSessions<T>(stats: string | undefined, run: () => T): T {
  vi.stubEnv(SESSIONS_VARIABLE, stats === undefined ? 'off' : undefined);
  vi.stubEnv(SESSION_STATS_VARIABLE, stats);
  try {
    return run();
  } finally {
    vi.unstubAllEnvs();
  }
}

describe.skipIf(!enabled)('engine sessions on a multi-module Gradle build', () => {
  const stats = path.join(base, 'gradle-stats');
  let root: string;
  let alone: ParityRun;
  let shared: ParityRun;

  beforeAll(() => {
    root = gradleModulesProject(path.join(base, 'gradle'), 'sessions', MODULES);
    alone = withSessions(undefined, () => analyzedRun(root, { gradle, preset: 'java' }));
  }, BUILD_TIMEOUT_MS);

  beforeAll(() => {
    shared = withSessions(stats, () => analyzedRun(root, { gradle, preset: 'java' }));
  }, BUILD_TIMEOUT_MS);

  it('give the findings and reports the build has without them, and serve its requests', () => {
    expect(shared.reports).toEqual(alone.reports);
    expect(shared.findings).toEqual(alone.findings);
    expect(servedUnits(statsLines(stats)) > 0).toBe(engineOn);
  });
});

describe.skipIf(!enabled)('engine sessions on a Maven build', () => {
  const policy = { quick: true };
  let project: string;
  let alone: readonly unknown[];
  let shared: readonly unknown[];

  beforeAll(() => {
    [, project] = twinProjects();
    alone = withSessions(undefined, () => collectJavaFindings(project, { maven, policy }));
  }, BUILD_TIMEOUT_MS);

  beforeAll(() => {
    shared = withSessions(path.join(base, 'maven-stats'), () =>
      collectJavaFindings(project, { maven, policy }),
    );
  }, BUILD_TIMEOUT_MS);

  it('give the findings the build has without them', () => {
    expect(comparable(shared)).toEqual(comparable(alone));
  });
});
