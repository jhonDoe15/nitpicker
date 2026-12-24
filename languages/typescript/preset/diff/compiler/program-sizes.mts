export type Sizing = {
  readonly perThousandFiles: number;
  readonly base: number;
  readonly program?: number;
  readonly programInChildren?: true;
};

/** What compiles the programs: tsrs, or another compiler (tsgo, or the project's own TypeScript). */
export type Compilers = 'tsrs' | 'other';

const NODE_PROCESS_MEGABYTES = 300;
const TYPED_TOOLS_MEGABYTES = 400;

const TSRS_SIZES = new Map<string, Sizing>([
  [
    'eslint-lint',
    { perThousandFiles: 600, base: TYPED_TOOLS_MEGABYTES, program: 600, programInChildren: true },
  ],
  [
    'typescript-typecheck',
    {
      perThousandFiles: 200,
      base: NODE_PROCESS_MEGABYTES,
      program: 600,
      programInChildren: true,
    },
  ],
  [
    'structure',
    {
      perThousandFiles: 200,
      base: NODE_PROCESS_MEGABYTES,
      program: 900,
      programInChildren: true,
    },
  ],
  ['coding-standards', { perThousandFiles: 150, base: TYPED_TOOLS_MEGABYTES, program: 0 }],
  ['eslint-errors', { perThousandFiles: 512, base: TYPED_TOOLS_MEGABYTES }],
  ['eslint-logging', { perThousandFiles: 512, base: TYPED_TOOLS_MEGABYTES }],
  ['eslint-module-effects', { perThousandFiles: 512, base: TYPED_TOOLS_MEGABYTES }],
  ['entry-points', { perThousandFiles: 420, base: NODE_PROCESS_MEGABYTES }],
  ['dead-code', { perThousandFiles: 380, base: TYPED_TOOLS_MEGABYTES }],
  ['prettier-format', { perThousandFiles: 320, base: NODE_PROCESS_MEGABYTES }],
  ['dependency-architecture', { perThousandFiles: 250, base: NODE_PROCESS_MEGABYTES }],
  ['duplicates', { perThousandFiles: 120, base: NODE_PROCESS_MEGABYTES }],
  ['coupling', { perThousandFiles: 40, base: NODE_PROCESS_MEGABYTES }],
  ['test-runtime', { perThousandFiles: 40, base: NODE_PROCESS_MEGABYTES }],
]);

const OTHER_COMPILER_SIZES = new Map<string, Sizing>([
  [
    'eslint-lint',
    { perThousandFiles: 600, base: TYPED_TOOLS_MEGABYTES, program: 1750, programInChildren: true },
  ],
  [
    'typescript-typecheck',
    {
      perThousandFiles: 1000,
      base: NODE_PROCESS_MEGABYTES,
      program: 1850,
      programInChildren: true,
    },
  ],
  [
    'structure',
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
