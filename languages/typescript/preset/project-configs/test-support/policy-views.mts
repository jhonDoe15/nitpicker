import { layoutTransformFor as untypedLayoutTransformFor } from '../../tool-configs.mts';
import type { HeadPolicyFile } from '../../typed/head-policy-types.mts';

export type Policy = HeadPolicyFile;

export function layoutTransformFor(
  name: string,
  layout: Parameters<typeof untypedLayoutTransformFor>[1],
): (text: string, target: string) => string {
  const transform = untypedLayoutTransformFor(name, layout);
  if (transform === undefined) {
    throw new Error(`no layout transform for ${name}`);
  }
  return transform;
}
