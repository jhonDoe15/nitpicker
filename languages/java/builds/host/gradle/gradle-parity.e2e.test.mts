import {
  appendFileSync,
  mkdirSync,
  writeFileSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { HOSTS_OFF_VARIABLE, TRACE_VARIABLE } from '../config/host-environment.config.mts';
import { hostedEvery, otherOutcomes } from '../session/test-support/report-parity.mts';
import {
  analyzedRun,
  fixtureProject,
  gradleModulesProject,
  type ParityModules,
  type ParityRun,
} from '../session/test-support/parity-project.mts';

const BUILD_TIMEOUT_MS = 300_000;
const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const JAVA_MODULES: ParityModules = [
  ['guards-project', 'guards'],
  ['effects-project', 'effects'],
  ['guards-project', 'guards-again'],
];
const JAVA_TOOLS = [
  'net.sourceforge.pmd.cli.PmdCli',
  'de.thetaphi.forbiddenapis.cli.CliMain',
  'com.google.googlejavaformat.java.Main',
  'CpdReport',
  'StructureMetrics',
  'javac',
  'jdeps',
];
const ENGINE_TOOLS = [
  'net.sourceforge.pmd.cli.PmdCli',
  'de.thetaphi.forbiddenapis.cli.CliMain',
  'CpdReport',
  'StructureMetrics',
  'jdeps',
];
const engineOn = findEngine(process.env) !== undefined;
const JAVA_STARTED = engineOn
  ? JAVA_TOOLS.filter((tool) => !ENGINE_TOOLS.includes(tool))
  : JAVA_TOOLS;
const JAVA_SKIPPED = engineOn ? ENGINE_TOOLS : [];
const KOTLIN_TOOLS = [
  'io.gitlab.arturbosch.detekt.cli.Main',
  'nitpicker.kotlinpsi.KotlinPsi',
  'org.jetbrains.kotlin.cli.jvm.K2JVMCompiler',
  'com.pinterest.ktlint.Main',
];
const KOTLIN_MODULES = 2;
const base = mkdtempSync(path.join(tmpdir(), 'nitpicker-gradle-hosts-'));

afterAll(() => {
  rmSync(base, { recursive: true, force: true });
});

function javaProject(): string {
  return gradleModulesProject(path.join(base, 'java'), 'hosts', JAVA_MODULES);
}

function kotlinProject(): string {
  const root = fixtureProject('kotlin-multi-project', path.join(base, 'kotlin'));
  appendFileSync(
    path.join(root, 'lib', 'build.gradle.kts'),
    '\nkotlin {\n    jvmToolchain(11)\n}\n',
  );
  const sources = path.join(root, 'lib', 'src', 'main', 'kotlin', 'demo [x]');
  mkdirSync(sources, { recursive: true });
  for (const [index, name] of ['zz', 'aa', '.hidden', 'b c'].entries()) {
    writeFileSync(path.join(sources, `${name}.kt`), `package demo\n\nfun  bad${index}( ) {  }\n`);
  }
  return root;
}

function analyze(root: string, preset: string, trace: string | undefined): ParityRun {
  vi.stubEnv(HOSTS_OFF_VARIABLE, trace === undefined ? '1' : undefined);
  vi.stubEnv(TRACE_VARIABLE, trace);
  try {
    return analyzedRun(root, { gradle, preset });
  } finally {
    vi.unstubAllEnvs();
  }
}

function traceLines(preset: string): string[] {
  const trace = tracePath(preset);
  return existsSync(trace) ? readFileSync(trace, 'utf8').split('\n') : [];
}

function tracePath(preset: string): string {
  return path.join(base, `${preset}-trace.log`);
}

const CASES = [
  {
    preset: 'java',
    project: javaProject,
    tools: JAVA_STARTED,
    skipped: JAVA_SKIPPED,
    modules: JAVA_MODULES.length,
  },
  {
    preset: 'kotlin',
    project: kotlinProject,
    tools: KOTLIN_TOOLS,
    skipped: [],
    modules: KOTLIN_MODULES,
  },
];

describe.skipIf(!enabled).each(CASES)(
  'the shared tool JVMs of a Gradle build with $preset subprojects',
  ({ preset, project, tools, skipped, modules }) => {
    let root: string;
    let fresh: ParityRun;
    let hosted: ParityRun;

    beforeAll(() => {
      root = project();
      fresh = analyze(root, preset, undefined);
    }, BUILD_TIMEOUT_MS);

    beforeAll(() => {
      hosted = analyze(root, preset, tracePath(preset));
    }, BUILD_TIMEOUT_MS);

    it('write the reports of fresh JVMs, and host the tools', () => {
      expect(hosted.reports).toEqual(fresh.reports);
      expect(hosted.findings).toEqual(fresh.findings);
      expect(hostedEvery(traceLines(preset), tools, modules)).toEqual(tools.map(() => true));
      expect(hostedEvery(traceLines(preset), skipped, 1)).toEqual(skipped.map(() => false));
      expect(otherOutcomes(traceLines(preset))).toEqual([]);
    });
  },
);
