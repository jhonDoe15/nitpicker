import type { TSESTree } from '@typescript-eslint/utils';
import { callChain, type CallChain, type OrmSite } from './chains.mts';
import { builderSite } from './builders.mts';
import { modelSite } from './models.mts';

export type FoundSite = OrmSite & { readonly chain: CallChain };

export function readSite(call: TSESTree.Node): FoundSite | undefined {
  const chain = callChain(call);
  const site = builderSite(chain) ?? modelSite(chain);
  return site === undefined ? undefined : { ...site, chain };
}
