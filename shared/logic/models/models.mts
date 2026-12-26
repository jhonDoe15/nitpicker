import { foldTerm } from '../terms.mts';
import type { Model, ModelName, Term } from '../typed/term-types.mts';

const MODELS: Readonly<Record<ModelName, Model>> = Object.freeze({
  size: {
    integer: true,
    bounded: true,
    stable: true,
    reason: 'a size or length is a whole number, never negative',
  },
  index: {
    integer: true,
    bounded: true,
    stable: true,
    reason: 'an index search returns -1 or a position',
  },
  absolute: {
    bounded: true,
    stable: true,
    reason: 'an absolute value is never negative',
  },
  random: {
    bounded: true,
    stable: false,
    reason: 'a random number is at least 0 and below 1',
  },
  stable: { stable: true, reason: 'the same call returns the same value' },
});

export function modelOf(node: Term): Model | undefined {
  return node.model === undefined ? undefined : MODELS[node.model];
}

export function isStableModel(node: Term): boolean {
  return modelOf(node)?.stable === true;
}

function modelsIn(terms: readonly Term[]): Model[] {
  return terms.flatMap((root) =>
    foldTerm<Model[]>(root, (node, children) => {
      const own = modelOf(node);
      return [...children.flat(), ...(own?.bounded === true ? [own] : [])];
    }),
  );
}

export function modelReason(terms: readonly Term[]): string | undefined {
  return modelsIn(terms)[0]?.reason;
}

export function hasModels(terms: readonly Term[]): boolean {
  return modelsIn(terms).length > 0;
}
