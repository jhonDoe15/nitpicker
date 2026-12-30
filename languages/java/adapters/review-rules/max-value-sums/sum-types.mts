import type { Token } from '../../reuse/jvm-reuse-types.mts';

export type Span = { readonly from: number; readonly to: number };

export type Param = { readonly name: string; readonly defaultValue?: Span };

export type OpenFrame = { readonly open: number; readonly body: Span };

export type Frame = OpenFrame & { readonly name: string; readonly params: Param[] };

export type BareSource = {
  readonly file: string;
  readonly kotlin: boolean;
  readonly tokens: readonly Token[];
  readonly partner: Int32Array;
  readonly opener: Int32Array;
};

export type SourceFile = BareSource & { readonly frames: Frame[] };

export type ForwardStep = { readonly index: number; readonly end: number; readonly group: boolean };
