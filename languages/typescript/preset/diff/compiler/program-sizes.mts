import { ESLINT_LINT, TYPESCRIPT_TYPECHECK } from '../../checks/constants.mts';

export type Sizing = {
  readonly perThousandFiles: number;
  readonly base: number;
  readonly program?: number;
  readonly programInChildren?: true;
};

/** What compiles the programs: tsrs, or another compiler (tsgo, or the project's own TypeScript). */
export type Compilers = 'tsrs' | 'other';

const STRUCTURE = 'structure';
const NODE_PROCESS_MEGABYTES = 300;
const TYPED_TOOLS_MEGABYTES = 400;

const TSRS_SIZES = new Map<string, Sizing>([
  [
    ESLINT_LINT,
    { perThousandFiles: 270, base: TYPED_TOOLS_MEGABYTES, program: 900, programInChildren: true },
  ],
  [
    TYPESCRIPT_TYPECHECK,
    {
      perThousandFiles: 70,
      base: NODE_PROCESS_MEGABYTES,
      program: 600,
      programInChildren: true,
    },
  ],
  [
    STRUCTURE,
    {
      perThousandFiles: 200,
      base: NODE_PROCESS_MEGABYTES,
      program: 900,
      programInChildren: true,
    },
  ],
  ['coding-standards', { perThousandFiles: 90, base: TYPED_TOOLS_MEGABYTES, program: 0 }],
  ['eslint-errors', { perThousandFiles: 512, base: TYPED_TOOLS_MEGABYTES }],
  ['eslint-logging', { perThousandFiles: 512, base: TYPED_TOOLS_MEGABYTES }],
  ['eslint-module-effects', { perThousandFiles: 512, base: TYPED_TOOLS_MEGABYTES }],
  ['entry-points', { perThousandFiles: 20, base: NODE_PROCESS_MEGABYTES }],
  ['dead-code', { perThousandFiles: 45, base: NODE_PROCESS_MEGABYTES }],
  ['prettier-format', { perThousandFiles: 60, base: NODE_PROCESS_MEGABYTES }],
  ['dependency-architecture', { perThousandFiles: 55, base: NODE_PROCESS_MEGABYTES }],
  ['duplicates', { perThousandFiles: 125, base: NODE_PROCESS_MEGABYTES }],
  ['coupling', { perThousandFiles: 15, base: NODE_PROCESS_MEGABYTES }],
  ['test-runtime', { perThousandFiles: 25, base: NODE_PROCESS_MEGABYTES }],
]);

const OTHER_COMPILER_SIZES = new Map<string, Sizing>([
  [
    ESLINT_LINT,
    { perThousandFiles: 600, base: TYPED_TOOLS_MEGABYTES, program: 1750, programInChildren: true },
  ],
  [
    TYPESCRIPT_TYPECHECK,
    {
      perThousandFiles: 1000,
      base: NODE_PROCESS_MEGABYTES,
      program: 1850,
      programInChildren: true,
    },
  ],
  [
    STRUCTURE,
    {
      perThousandFiles: 700,
      base: NODE_PROCESS_MEGABYTES,
      program: 2850,
      programInChildren: true,
    },
  ],
  ['coding-standards', { perThousandFiles: 300, base: TYPED_TOOLS_MEGABYTES, program: 0 }],
]);

/** The measured peak of an analyzer's process tree, as a base, a program floor and a part per thousand files. */
export function sizingOf(analyzerName: string, compilers: Compilers): Sizing | undefined {
  const other = compilers === 'other' ? OTHER_COMPILER_SIZES.get(analyzerName) : undefined;
  return other ?? TSRS_SIZES.get(analyzerName);
}

const LONGEST_FIRST = [
  'coverage',
  'mutation',
  ESLINT_LINT,
  STRUCTURE,
  'dead-code',
  'duplicates',
  TYPESCRIPT_TYPECHECK,
];

export function executionPriorityOf(analyzerName: string): number {
  return LONGEST_FIRST.toReversed().indexOf(analyzerName) + 1;
}
