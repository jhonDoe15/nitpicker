import { escapeGlob } from '../../oxlint-translation.mts';
import type { Partition } from '../oxlint-shapes.mts';

export function withRules(partition: Partition, keeps: (rule: string) => boolean): Partition {
  return {
    ...partition,
    overrides: partition.overrides.map((override) => ({
      ...override,
      rules: Object.fromEntries(Object.entries(override.rules).filter(([rule]) => keeps(rule))),
    })),
  };
}

export function typeAwarePartition(
  partitions: readonly Partition[],
  typeAwareRules: ReadonlySet<string>,
): { readonly partition: Partition; readonly typeAware: true } | undefined {
  const overrides = partitions
    .flatMap((partition) => withRules(partition, (rule) => typeAwareRules.has(rule)).overrides)
    .filter(({ rules }) => Object.keys(rules).length > 0);
  if (overrides.length === 0) {
    return undefined;
  }
  const patterns = new Set(overrides.flatMap(({ files }) => files));
  const files = new Set(partitions.flatMap((partition) => partition.files));
  return {
    partition: {
      settings: {},
      files: [...files].filter((file) => patterns.has(escapeGlob(file))),
      overrides,
    },
    typeAware: true,
  };
}
