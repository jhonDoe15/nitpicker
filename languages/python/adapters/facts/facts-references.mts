import type { JsonNull } from '../analysis/typed/python-graph-types.mts';
import type {
  AttributeUse,
  LinkTarget,
  NameRef,
  Reference,
  ReferenceContext,
  Resolver,
} from './typed/facts-types.mts';

export function named(name: string, alias?: string | JsonNull): NameRef {
  return alias === null || alias === undefined || alias === name ? { name } : { name, alias };
}

const PACKAGE_WILDCARD = '.*';

type Importer = { readonly file: string; readonly resolver: Resolver };

function exactTarget(dotted: string, { file, resolver }: Importer): LinkTarget[] {
  const parts = dotted.split('.');
  const owners = parts.map((_, index) => {
    const length = parts.length - index;
    return {
      length,
      to: resolver.fileOf(resolver.moduleStem(parts.slice(0, length).join('.'), file)),
    };
  });
  const owner = owners.find(({ to }) => to !== undefined);
  if (owner === undefined) {
    return [];
  }
  const names = parts.slice(owner.length, owner.length + 1).map((name) => named(name));
  return [{ to: owner.to, names }];
}

function loadedTargets(
  { name }: Reference,
  fetched: readonly string[],
  { file, resolver }: Importer,
): LinkTarget[] {
  const names = fetched.map((fetchedName) => named(fetchedName));
  if (name.endsWith(PACKAGE_WILDCARD)) {
    const stem = resolver.moduleStem(name.slice(0, -PACKAGE_WILDCARD.length), file);
    return stem === undefined ? [] : resolver.filesUnder(stem).map((to) => ({ to, names }));
  }
  const to = resolver.fileOf(resolver.moduleStem(name, file));
  return to === undefined ? [] : [{ to, names }];
}

function attributeTargets(
  { binding, attributes }: AttributeUse,
  { file, resolver }: Importer,
): LinkTarget[] {
  if (binding.kind === 'module') {
    return exactTarget([binding.module, ...attributes].join('.'), { file, resolver });
  }
  const stem = resolver.baseStem(file, binding);
  const submodule = stem === undefined ? undefined : resolver.fileOf(`${stem}/${binding.name}`);
  return submodule === undefined
    ? []
    : [{ to: submodule, names: attributes.slice(0, 1).map((name) => named(name)) }];
}

export function referenceTargets(
  file: string,
  context: ReferenceContext,
): [Reference | AttributeUse, LinkTarget[]][] {
  const { scanned, resolver } = context;
  const importer = { file, resolver };
  const fetched = scanned[file]?.fetchedNames ?? [];
  const strings = (scanned[file]?.references ?? []).map((reference): [Reference, LinkTarget[]] => [
    reference,
    reference.dynamic
      ? loadedTargets(reference, fetched, importer)
      : exactTarget(reference.name, importer),
  ]);
  const attributes = context.referenceOnly.has(file)
    ? (scanned[file]?.attributeUses ?? []).map((use): [AttributeUse, LinkTarget[]] => [
        use,
        attributeTargets(use, importer),
      ])
    : [];
  return [...strings, ...attributes];
}
