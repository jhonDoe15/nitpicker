import type { ShapeNode } from '../jvm-types.mts';

export type Refusal = {
  readonly units: readonly string[];
  readonly subject: string;
  readonly counterexample: string;
};

export type NearFinding = {
  readonly verdict: string;
  readonly proof?: string | undefined;
  readonly units: readonly string[];
  readonly parameters: readonly { kind: string; a: ShapeNode; b: ShapeNode }[];
  readonly run?: readonly unknown[];
};

export type RuleFinding = {
  readonly rule?: string;
  readonly message: string;
  readonly identity?: string;
  readonly symbol?: string | undefined;
  readonly classification: string;
  readonly location?: { readonly line: number };
};
