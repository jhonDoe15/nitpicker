type TextSink = { readonly write: (text: string) => unknown };

export type PlanWriter = {
  readonly usesTypes: (typedFiles: () => number) => void;
  readonly end: (plan: object) => void;
};

const TYPESCRIPT_FILE = /\.[cm]?tsx?$/u;
const OPENING = /^\{"typedFiles":(?<count>\d+),/u;

export function isTypeScriptFile(name: string): boolean {
  return TYPESCRIPT_FILE.test(name);
}

/**
 * Writes a plan as one JSON object. Its first field goes out as soon as a file's config has a rule on that asks the
 * engine about types: how many TypeScript files the lint has, or 0 at the end when no config has such a rule.
 */
export function planWriter(stdout: TextSink): PlanWriter {
  const state = { isOpen: false };
  function usesTypes(typedFiles: () => number): void {
    if (!state.isOpen) {
      state.isOpen = true;
      stdout.write(`{"typedFiles":${String(typedFiles())},`);
    }
  }
  return {
    usesTypes,
    end: (plan) => {
      usesTypes(() => 0);
      stdout.write(`${JSON.stringify(plan).slice(1)}\n`);
    },
  };
}

/** The first field of a plan of which only the start is there; undefined for a lint without rules that ask. */
export function announcedFiles(start: string): number | undefined {
  const count = Number(OPENING.exec(start)?.groups?.['count'] ?? 0);
  return count === 0 ? undefined : count;
}
