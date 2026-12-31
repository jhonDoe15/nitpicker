import { availableParallelism } from 'node:os';
import { CORES_PER_PROJECT } from '../../../../shared/processes/machine-capacity.mts';
import { projectFilePaths } from '../../../../shared/project-files/project-files.mts';
import type { MonorepoCli, ProjectRow } from '../../project-types.mts';

const SMALL_SCRIPT_RUN = 12;
const SMALL_PROJECT_FILES = 100;
const SMALL_PROJECT_WEIGHT = 1;
const LEAST_CPUS_TO_SHARE = 3;
const MEDIUM_PROJECT_FILES = 500;
const SCRIPT_PRESETS = new Set(['typescript', 'javascript']);

export type Capacity = { readonly slots: number; readonly weightOf: (row: ProjectRow) => number };

function sizedWeight(row: ProjectRow, slots: number): number {
  const files = projectFilePaths(row.project.absolute).length;
  if (files <= SMALL_PROJECT_FILES) {
    return SMALL_PROJECT_WEIGHT;
  }
  return Math.min(slots, files <= MEDIUM_PROJECT_FILES ? 2 : CORES_PER_PROJECT);
}

export type PackageChecks = 'local' | 'single' | 'parallel';

export function packageChecksOf(
  rows: readonly ProjectRow[],
  capacity: Capacity,
  cli: MonorepoCli,
  cpus = availableParallelism(),
): PackageChecks {
  const packages = rows.filter(
    ({ selection, project }) => selection.selected && SCRIPT_PRESETS.has(project.preset),
  );
  if (packages.length <= SMALL_SCRIPT_RUN) return 'local';
  const small = (row: ProjectRow) =>
    cli.options.jobs === undefined
      ? capacity.weightOf(row) === SMALL_PROJECT_WEIGHT
      : projectFilePaths(row.project.absolute).length <= SMALL_PROJECT_FILES;
  return cpus <= 2 && packages.every(small) ? 'single' : 'parallel';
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
  const sizes = new Map(selected.map((row) => [row, sizedWeight(row, slots)]));
  const holdsSmall = [...sizes.values()].includes(SMALL_PROJECT_WEIGHT);
  const largest = holdsSmall && slots >= LEAST_CPUS_TO_SHARE ? slots - SMALL_PROJECT_WEIGHT : slots;
  const weights = new Map([...sizes].map(([row, size]) => [row, Math.min(largest, size)]));
  const [lightest = slots, next = slots] = [...weights.values()].toSorted((a, b) => a - b);
  return lightest + next > slots
    ? { slots: 1, weightOf: () => 1 }
    : { slots, weightOf: (row) => weights.get(row) ?? slots };
}
