import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';
import { fieldOf, fieldsOf, listOf } from '../../../../shared/values/readers.mts';
import { graphFindings } from '../dependency-graph/engine-graph/graph-findings.mts';
import { findingsOf } from '../quality-areas/typed/tooling.mts';
import type { Finding } from '../static-checks/shared.mts';

type Setting = { readonly policy?: object | undefined; readonly projectRoot?: string };
type Violated = { readonly summary?: unknown; readonly modules?: unknown };

const WRITTEN_DEPENDENCY = { module: '', moduleSystem: 'es6', dynamic: false };

function isInside(file: string): boolean {
  return !(file.startsWith('..') || path.isAbsolute(file));
}

function inProjectOf(files: readonly string[], use: (projectRoot: string) => Finding[]): Finding[] {
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-graph-project-'));
  try {
    for (const file of files.filter(isInside)) {
      const full = insideFolder(folder, file, 'the file');
      mkdirSync(path.dirname(full), { recursive: true });
      writeFileSync(full, '');
    }
    return use(folder);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

/** The findings of one analyzer of the import graph for a report as dependency-cruiser writes it. */
export function graphCheckFindings(
  report: Violated,
  analyzer: string,
  { policy, projectRoot }: Setting = {},
): Finding[] {
  const modules = listOf(report.modules).map((module) => ({
    source: String(fieldOf(module, 'source')),
    dependencies: listOf(fieldOf(module, 'dependencies')).map((dependency) => ({
      ...WRITTEN_DEPENDENCY,
      ...fieldsOf(dependency),
    })),
  }));
  const violations = listOf(fieldOf(report.summary, 'violations'));
  const graph = { modules, summary: { ...fieldsOf(report.summary), violations } };
  function findingsIn(root: string): Finding[] {
    return findingsOf(graphFindings(graph, { projectRoot: root, policy }, analyzer));
  }
  return projectRoot === undefined
    ? inProjectOf(
        modules.map(({ source }) => source),
        findingsIn,
      )
    : findingsIn(projectRoot);
}

/** The findings of the dependency rules for a report as dependency-cruiser writes it. */
export function architectureFindings(report: Violated, policy?: object): Finding[] {
  return graphCheckFindings(report, 'dependency-architecture', { policy });
}

/** What a finding says, without the sentence on how to allow it. */
export function statedMessage({ message }: Pick<Finding, 'message'>): string {
  return message.replace(/\.? If this is intended, add .*$/su, '');
}
