import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { childrenNamed, parseXml } from '../../../../shared/ingest/report-records.mts';
import type { XmlElement } from '../../../../shared/ingest/typed/xml-types.mts';
import { escapeXml } from '../../../../shared/xml/xml-write.mts';
import { junitLauncherVersion } from '../maven-tests.mts';
import type { MutationRun } from '../typed/maven-values.mts';
import { runPit } from './maven-pit.mts';

type PitRequest = Parameters<typeof runPit>[0];

const EMPTY_REPORT = '<mutations/>';
const ONLY_TEST_TASK = 'test';
const STATUS_ORDER = [
  'KILLED',
  'TIMED_OUT',
  'MEMORY_ERROR',
  'RUN_ERROR',
  'NON_VIABLE',
  'SURVIVED',
  'NO_COVERAGE',
];
const MUTATION_KEY = [
  'mutatedClass',
  'mutatedMethod',
  'methodDescription',
  'lineNumber',
  'mutator',
  'indexes',
  'blocks',
  'description',
];

function content(element: XmlElement): string {
  return element.children.length === 0
    ? escapeXml(element.text ?? '')
    : element.children.map(written).join('');
}

function written(element: XmlElement): string {
  const attributes = Object.entries(element.attrs)
    .map(([name, value]) => ` ${name}="${escapeXml(value ?? '')}"`)
    .join('');
  return `<${element.name}${attributes}>${content(element)}</${element.name}>`;
}

function keyOf(mutation: XmlElement): string {
  return MUTATION_KEY.map((name) => childrenNamed(mutation, name).map(content).join('')).join('|');
}

function rankOf(mutation: XmlElement): number {
  const rank = STATUS_ORDER.indexOf(mutation.attrs['status'] ?? '');
  return rank === -1 ? STATUS_ORDER.length : rank;
}

/** One report of several test tasks' reports: each mutant once, with the best status any task gave it. */
export function mergedMutations(reports: readonly string[]): string {
  const best = new Map<string, XmlElement>();
  const mutations = reports.flatMap((report) => childrenNamed(parseXml(report), 'mutation'));
  for (const mutation of mutations) {
    const key = keyOf(mutation);
    const known = best.get(key);
    if (known === undefined || rankOf(mutation) < rankOf(known)) {
      best.set(key, mutation);
    }
  }
  const body = [...best.values()].map(written).join('');
  return `<?xml version="1.0" encoding="UTF-8"?>\n<mutations>${body}</mutations>\n`;
}

function withLauncher(tools: PitRequest['tools'], run: MutationRun): PitRequest['tools'] {
  const version = junitLauncherVersion(run.classpath);
  return version === undefined ? tools : { ...tools, [`launcher-${version}`]: [...run.launcher] };
}

/** Runs PIT once per test task of a Gradle module, as the Gradle tasks do, into one report. */
export function runPitTasks(request: PitRequest, runs: readonly MutationRun[]): void {
  const pitRoot = path.join(request.reportDir, 'pit');
  rmSync(pitRoot, { recursive: true, force: true });
  const several = runs.length > 1;
  const used = runs.filter((run) => run.name === ONLY_TEST_TASK || run.tests.length > 0);
  for (const run of used) {
    runPit({
      ...request,
      module: { ...request.module, testJvmArgs: [...run.jvmArgs] },
      classpaths: { testRuntime: [...run.classpath] },
      tools: withLauncher(request.tools, run),
      task: {
        ...{ tests: run.tests, java: run.java, options: run.options },
        ...{ history: `${run.name}.history`, part: several ? run.name : '' },
      },
    });
  }
  const report = path.join(pitRoot, 'mutations.xml');
  const parts = several
    ? used
        .map((run) => path.join(pitRoot, run.name, 'mutations.xml'))
        .filter((part) => existsSync(part))
    : [];
  if (parts.length > 0) {
    writeFileSync(report, mergedMutations(parts.map((part) => readFileSync(part, 'utf8'))));
  }
  if (!existsSync(report)) {
    mkdirSync(pitRoot, { recursive: true });
    writeFileSync(report, EMPTY_REPORT);
  }
}
