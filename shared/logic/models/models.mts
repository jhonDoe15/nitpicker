import { foldTerm } from '../terms.mts';
import type { Model, ModelName, Term } from '../typed/term-types.mts';

const MODELS: Readonly<Record<ModelName, Model>> = Object.freeze({
  size: {
    integer: true,
    bounded: true,
    stable: true,
  },
  index: {
    integer: true,
    bounded: true,
    stable: true,
  },
  absolute: {
    bounded: true,
    stable: true,
  },
  random: {
    bounded: true,
    stable: false,
  },
  stable: { stable: true },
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

export function hasModels(terms: readonly Term[]): boolean {
  return modelsIn(terms).length > 0;
}
