import type { RuleFinding } from '../../finding-parts.mts';

export type FamilyFinding = RuleFinding;

export type KeyTable = {
  readonly file: string;
  readonly name: string;
  readonly line: number;
  readonly keys: readonly string[];
  readonly checked: boolean;
  readonly uniform: boolean;
};
