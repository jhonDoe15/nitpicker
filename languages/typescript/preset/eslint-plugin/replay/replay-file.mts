import { closeSync, openSync, writeSync } from 'node:fs';

const SET_KINDS = ['file', 'ownFile', 'rule', 'typedFile', 'typedRule', 'handBack'] as const;
export const FINDING_KIND = 'finding';

export type SetKind = (typeof SET_KINDS)[number];

export type ReplaySections = Readonly<Record<Exclude<SetKind, 'handBack'>, readonly string[]>> & {
  readonly handBack?: readonly string[];
  readonly finding: readonly unknown[];
};

/** The `handBack` value for a rule the engine did not answer on one file. */
export function handBackKey(file: string, ruleId: string): string {
  return JSON.stringify([file, ruleId]);
}

export function isSetKind(kind: unknown): kind is SetKind {
  return SET_KINDS.some((each) => each === kind);
}

function appendRow(descriptor: number, kind: string, value: unknown): void {
  writeSync(descriptor, `${JSON.stringify([kind, value])}\n`);
}

export function writeReplay(file: string, sections: ReplaySections): void {
  const descriptor = openSync(file, 'w');
  try {
    for (const kind of [...SET_KINDS, FINDING_KIND] as const) {
      for (const value of sections[kind] ?? []) {
        appendRow(descriptor, kind, value);
      }
    }
  } finally {
    closeSync(descriptor);
  }
}
