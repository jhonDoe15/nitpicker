import { textOf } from '../../../../shared/values/readers.mts';
import { sourceRoot as rootValue } from '../layout.mts';

type CloneSide = { readonly file: string; readonly line: unknown };

export type JscpdClone = {
  readonly first: CloneSide;
  readonly second: CloneSide;
  readonly fragment?: unknown;
  readonly lines?: unknown;
  readonly tokens?: unknown;
};

export const sourceRoot: string = textOf(rootValue);
