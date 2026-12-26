import { mkdirSync } from 'node:fs';
import { javaCloneNoise } from '../../guards/clones/java-clones.mts';
import { existingRoot } from './duplicate-views.mts';
import { sourceFilesUnder } from '../../../../shared/renamed-clones/files.mts';
import { withoutImportOnlyClones } from '../../../../core/tooling/jscpd/import-only.mts';
import {
  skippedFolderGlobs,
  JVM_SKIPPED_FOLDERS,
} from '../../../../core/tooling/jscpd/skipped-folders.mts';
import {
  duplicateFindings,
  readRuns,
  type DuplicateRead,
} from '../../../../core/tooling/jscpd/findings/duplicate-findings.mts';
import { DUPLICATES_REPORT, runJscpd } from '../../../../core/tooling/jscpd/run-jscpd.mts';
import type { Finding } from '../../../../shared/values/findings.mts';
import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';
import { generatedDirectoryGlobs, isGeneratedJvm } from '../generated/generated-sources.mts';

type DuplicatesRun = {
  reportRoot: string;
  manifest: unknown;
  format?: string;
  rootsKey?: string;
  reportFile?: string;
  skippedFolders?: readonly string[] | undefined;
  renamedExtensions?: string[];
  analyzeGeneratedSources: boolean;
  environment?: Readonly<Record<string, string | undefined>> | undefined;
};

const GLOB_SYNTAX = /[*?[\]{}()!@+]/gu;

function literalGlob(file: string): string {
  return `**/${file.replaceAll(GLOB_SYNTAX, String.raw`\$&`)}`;
}

export function runJavaDuplicates(
  projectRoot: string,
  {
    reportRoot,
    manifest,
    format = 'java',
    rootsKey = 'sourceRoots',
    reportFile = DUPLICATES_REPORT,
    skippedFolders = JVM_SKIPPED_FOLDERS,
    renamedExtensions = ['.java'],
    analyzeGeneratedSources,
    environment = {},
  }: DuplicatesRun,
): void {
  const roots = textsOf(fieldOf(manifest, rootsKey)).filter((root) =>
    existingRoot(projectRoot, root),
  );
  const excluded = textsOf(fieldOf(manifest, 'kotlinExcludedFiles'));
  const generatedIgnores = analyzeGeneratedSources ? [] : generatedDirectoryGlobs(projectRoot);
  const renamedFiles = sourceFilesUnder(projectRoot, roots, renamedExtensions).filter(
    (file) =>
      !excluded.includes(file) && (analyzeGeneratedSources || !isGeneratedJvm(projectRoot, file)),
  );
  mkdirSync(reportRoot, { recursive: true });
  runJscpd({
    cwd: projectRoot,
    roots: roots.map((root) => root || '.'),
    format,
    ignore: [
      ...skippedFolderGlobs(skippedFolders),
      ...excluded.map(literalGlob),
      ...generatedIgnores,
    ],
    reportRoot,
    reportFile,
    together: false,
    environment,
    renamed: {
      syntax: format,
      files: renamedFiles,
    },
  });
}

export function readDuplicateFindings(
  reportRoot: string,
  {
    reportFile = DUPLICATES_REPORT,
    format = 'java',
    projectRoot,
    skip = () => false,
  }: Partial<Pick<DuplicateRead, 'reportFile' | 'projectRoot' | 'skip'>> & { format?: string } = {},
): Finding[] {
  const isNoise = projectRoot === undefined ? () => false : javaCloneNoise(projectRoot);
  return duplicateFindings(withoutImportOnlyClones(readRuns(reportRoot, reportFile), format), {
    reportRoot,
    reportFile,
    projectRoot,
    syntax: format,
    skip: (clone) => skip(clone) || isNoise(clone),
  });
}
