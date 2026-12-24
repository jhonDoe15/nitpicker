import type { BareSource } from '../sum-types.mts';
import type { Token } from '../../../reuse/jvm-reuse-types.mts';

export function partnerAt(source: Pick<BareSource, 'partner'>, index: number): number {
  return source.partner[index] ?? -1;
}

export function openerAt(source: Pick<BareSource, 'opener'>, index: number): number {
  return source.opener[index] ?? -1;
}

export function lineAt(tokens: readonly Token[], index: number): number {
  return tokens[index]?.line ?? 0;
}
