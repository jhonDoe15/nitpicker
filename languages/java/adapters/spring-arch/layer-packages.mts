import { simpleName } from './contract-types.mts';
import type { ArchViolation } from './spring-arch-types.mts';

const LAYOUT = 'spring-layout';
const NAMED_CLASSES = 3;

export type LayerPackage = {
  readonly first: ArchViolation;
  readonly classes: string[];
  readonly names: Set<string>;
};

export function isLayerPackage({ rule, detail }: ArchViolation): boolean {
  return rule === LAYOUT && detail !== '';
}

function compareText(left: string, right: string): number {
  if (left === right) {
    return 0;
  }
  return left < right ? -1 : 1;
}

export function layerPackages(
  violations: readonly ArchViolation[],
  keptPath: (violation: ArchViolation) => string | undefined,
): Map<string, LayerPackage> {
  const kept = violations
    .filter(isLayerPackage)
    .flatMap((violation) => {
      const file = keptPath(violation);
      return file === undefined ? [] : [{ violation, file }];
    })
    .sort((left, right) => compareText(left.file, right.file));
  const layers = new Map<string, LayerPackage>();
  for (const { violation } of kept) {
    const { className, detail } = violation;
    const layer = layers.get(detail);
    if (layer === undefined) {
      layers.set(detail, {
        first: violation,
        classes: [simpleName(className)],
        names: new Set([className]),
      });
    } else if (!layer.names.has(className)) {
      layer.names.add(className);
      layer.classes.push(simpleName(className));
    }
  }
  return layers;
}

function namedClasses(classes: readonly string[]): string {
  const named = classes.slice(0, NAMED_CLASSES).join(', ');
  const more = classes.length - NAMED_CLASSES;
  return more > 0 ? `${named} and ${String(more)} more` : named;
}

export function layerPackageMessage(
  layer: string,
  classes: readonly string[],
  root: string,
): string {
  const moved = `Move the ${String(classes.length)} classes under ${root}.${layer} (${namedClasses(classes)})`;
  const target = `into the feature packages they belong to, ${root}.<feature>`;
  const feature = "each holding that feature's controller, service and repository together";
  return `${moved} ${target}, ${feature} (pure utilities go to ${root}.shared); "${layer}" is a layer package.`;
}
