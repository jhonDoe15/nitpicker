import { existsSync } from 'node:fs';
import path from 'node:path';
import { readDuplicateFindings, runJavaDuplicates } from '../metrics/java-duplicates.mts';
import type { DuplicateRead } from '../../../../core/tooling/jscpd/findings/duplicate-findings.mts';
import type { Finding } from '../../../../shared/values/findings.mts';

type DuplicateRun = {
  readonly reportRoot: string;
  readonly manifest: unknown;
  readonly skippedFolders: readonly string[] | undefined;
  readonly environment?: Readonly<Record<string, string | undefined>> | undefined;
  readonly analyzeGeneratedSources: boolean;
};

const KOTLIN_DUPLICATES = {
  format: 'kotlin',
  rootsKey: 'kotlinSourceRoots',
  reportFile: 'kotlin-duplicates.json',
  renamedExtensions: ['.kt', '.kts'],
};

export function runKotlinDuplicates(
  projectRoot: string,
  { reportRoot, manifest, skippedFolders, environment, analyzeGeneratedSources }: DuplicateRun,
): void {
  runJavaDuplicates(projectRoot, {
    ...KOTLIN_DUPLICATES,
    reportRoot,
    manifest,
    skippedFolders,
    environment,
    analyzeGeneratedSources,
  });
}

export function readKotlinDuplicateFindings(reportRoot: string, projectRoot: string): Finding[] {
  return existsSync(path.join(reportRoot, KOTLIN_DUPLICATES.reportFile))
    ? readDuplicateFindings(reportRoot, {
        reportFile: KOTLIN_DUPLICATES.reportFile,
        format: KOTLIN_DUPLICATES.format,
        projectRoot,
      })
    : [];
}

export function readProjectDuplicateFindings(
  reportRoot: string,
  {
    preset,
    projectRoot,
    skip,
  }: { preset: string; projectRoot: string; skip?: DuplicateRead['skip'] },
): Finding[] {
  return [
    ...readDuplicateFindings(reportRoot, { projectRoot, skip }),
    ...(preset === 'kotlin' ? readKotlinDuplicateFindings(reportRoot, projectRoot) : []),
  ];
}
