import { existsSync, readFileSync } from 'node:fs';
import { evaluateDuplicates } from '../../../../shared/rules/duplicates.mts';
import {
  renamedClones,
  renamedFindings,
  withoutRenamedCopies,
} from '../../../../shared/renamed-clones/findings.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import type { Finding } from '../../../../shared/values/findings.mts';
import type { DuplicateClone } from '../duplicate-scan.mts';
import { jscpdClones } from '../jscpd-clones.mts';
import { DUPLICATES_TOOL, insideReportRoot, renamedReportFile } from '../run-jscpd.mts';

type Clone = DuplicateClone;

export type DuplicateRead = {
  readonly reportRoot: string;
  readonly reportFile: string;
  readonly projectRoot?: string | undefined;
  readonly syntax: string;
  readonly skip?: ((clone: Clone) => boolean) | undefined;
};

export function readRuns(reportRoot: string, reportFile: string): Clone[] {
  const runs = listOf(
    fieldOf(parseJson(readFileSync(insideReportRoot(reportRoot, reportFile), 'utf8')), 'runs'),
  );
  return runs.flatMap((run) => jscpdClones(fieldOf(run, 'report'), [textOf(fieldOf(run, 'root'))]));
}

export function duplicateFindings(
  plain: Clone[],
  { reportRoot, reportFile, projectRoot, syntax, skip = () => false }: DuplicateRead,
): Finding[] {
  const renamedFile = renamedReportFile(reportFile);
  const renamed =
    projectRoot !== undefined && existsSync(insideReportRoot(reportRoot, renamedFile))
      ? renamedClones(readRuns(reportRoot, renamedFile), { projectRoot, syntax })
      : [];
  function kept(clones: Clone[]): Clone[] {
    return clones.filter((clone) => !skip(clone));
  }
  return [
    ...evaluateDuplicates(kept(withoutRenamedCopies(plain, renamed)), DUPLICATES_TOOL),
    ...renamedFindings(kept(renamed), DUPLICATES_TOOL),
  ];
}
