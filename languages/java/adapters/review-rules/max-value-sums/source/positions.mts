import type { BareSource } from '../sum-types.mts';
import type { Token } from '../../../reuse/jvm-reuse-types.mts';

export function partnerAt(source: BareSource, index: number): number {
  return source.partner[index] ?? -1;
}

export function openerAt(source: BareSource, index: number): number {
  return source.opener[index] ?? -1;
}

export function lineAt(tokens: readonly Token[], index: number): number {
  return tokens[index]?.line ?? 0;
}
