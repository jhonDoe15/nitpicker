import { fieldOf } from '../../values/readers.mts';

type DiskProblem = {
  readonly code: RegExp;
  readonly advice: (place: string) => string;
};

const PROBLEMS: readonly DiskProblem[] = [
  {
    code: /\b(?:ENOSPC|EDQUOT)\b|No space left on device|Disk quota exceeded/u,
    advice: (place) =>
      `No space is left for ${place}. Free space on that disk, or point TMPDIR and ` +
      'NITPICKER_CACHE_DIR at a disk with room.',
  },
  {
    code: /\bEROFS\b|Read-only file system/u,
    advice: (place) =>
      `${place} is on a read-only file system. A run writes into the repository (its .git folder ` +
      'and reports) and into TMPDIR, so they must be writable.',
  },
  {
    code: /\bEACCES\b/u,
    advice: (place) =>
      `This user may not use ${place}. Check who owns it: a run as another user, often root in ` +
      'a container, leaves files the next run cannot change.',
  },
];

const UNNAMED_PLACE = 'the checkout or TMPDIR';

function placeOf(error: unknown): string {
  const place = fieldOf(error, 'dest') ?? fieldOf(error, 'path');
  return typeof place === 'string' ? place : UNNAMED_PLACE;
}

/** One line of advice for a failure caused by a full, read-only or protected disk. */
export function diskHint(error: unknown): string | undefined {
  const pending: unknown[] = [error];
  for (const current of pending) {
    const text = current instanceof Error ? current.message : String(current);
    const problem = PROBLEMS.find(({ code }) => code.test(text));
    if (problem !== undefined) {
      return problem.advice(placeOf(current));
    }
    const cause = current instanceof Error ? current.cause : undefined;
    if (cause !== undefined && !pending.includes(cause)) {
      pending.push(cause);
    }
  }
  return undefined;
}
