import { readFileSync, readdirSync } from 'node:fs';
import { appendAll } from '../../../lists/lists.mts';
import { valueOr } from '../../../values/attempt/attempt.mts';

export type ProcessFiles = {
  readonly text: (file: string) => string | undefined;
  readonly names: (folder: string) => readonly string[];
};

const KIB_PER_MIB = 1024;
const RESIDENT_LINE = /^VmRSS:\s+(?<kib>\d+)\s+kB$/mu;

const PROC_FILES: ProcessFiles = {
  text: (file) => valueOr(() => readFileSync(file, 'utf8'), undefined),
  names: (folder) => valueOr(() => readdirSync(folder), []),
};

function residentKib(files: ProcessFiles, pid: number): number | undefined {
  const kib = RESIDENT_LINE.exec(files.text(`/proc/${String(pid)}/status`) ?? '')?.groups?.['kib'];
  return kib === undefined ? undefined : Number(kib);
}

function childrenOf(files: ProcessFiles, pid: number): readonly number[] {
  const tasks = `/proc/${String(pid)}/task`;
  return files
    .names(tasks)
    .flatMap((task) => (files.text(`${tasks}/${task}/children`) ?? '').split(' '))
    .filter((child) => child.trim() !== '')
    .map(Number);
}

/** The resident size of `pid` and every process under it, or nothing where `/proc` cannot tell. */
export function treeResidentMegabytes(
  pid: number,
  files: ProcessFiles = PROC_FILES,
): number | undefined {
  const own = residentKib(files, pid);
  if (own === undefined) {
    return undefined;
  }
  const seen = new Set([pid]);
  const waiting = [...childrenOf(files, pid)];
  let kib = own;
  for (const child of waiting) {
    if (seen.has(child)) {
      continue;
    }
    seen.add(child);
    kib += residentKib(files, child) ?? 0;
    appendAll(waiting, childrenOf(files, child));
  }
  return Math.round(kib / KIB_PER_MIB);
}
