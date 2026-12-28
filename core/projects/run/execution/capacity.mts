import { availableParallelism } from 'node:os';
import { projectFilePaths } from '../../../../shared/project-files/project-files.mts';
import type { MonorepoCli, ProjectRow } from '../../project-types.mts';

const SMALL_TYPESCRIPT_RUN = 12;

export function sharePackageChecks(rows: readonly ProjectRow[]): boolean {
  return (
    rows.filter(({ selection, project }) => selection.selected && project.preset === 'typescript')
      .length > SMALL_TYPESCRIPT_RUN
  );
}

const CPUS_PER_PROJECT = 4;
const SMALL_PROJECT_FILES = 100;
const MEDIUM_PROJECT_FILES = 500;

export type Capacity = { readonly slots: number; readonly weightOf: (row: ProjectRow) => number };

function sizedWeight(row: ProjectRow, slots: number): number {
  const files = projectFilePaths(row.project.absolute).length;
  if (files <= SMALL_PROJECT_FILES) {
    return 1;
  }
  return Math.min(slots, files <= MEDIUM_PROJECT_FILES ? 2 : CPUS_PER_PROJECT);
}

export function capacityOf(
  rows: readonly ProjectRow[],
  cli: MonorepoCli,
  cpus = availableParallelism(),
): Capacity {
  const selected = rows.filter(({ selection }) => selection.selected);
  const inProcess = cli.analyzers !== undefined && cli.projectWorker === undefined;
  if (inProcess || selected.length < 2) {
    return { slots: 1, weightOf: () => 1 };
  }
  if (cli.options.jobs !== undefined) {
    return { slots: Math.max(1, Math.min(selected.length, cli.options.jobs)), weightOf: () => 1 };
  }
  const slots = Math.max(1, cpus);
  const weights = new Map(selected.map((row) => [row, sizedWeight(row, slots)]));
  const [lightest = slots, next = slots] = [...weights.values()].toSorted((a, b) => a - b);
  return lightest + next > slots
    ? { slots: 1, weightOf: () => 1 }
    : { slots, weightOf: (row) => weights.get(row) ?? slots };
}
