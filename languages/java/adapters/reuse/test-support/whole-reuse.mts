import { readReusePart, withSharedUsage } from '../jvm-reuse-facts.mts';

export function readJvmReuse(
  projectRoot: string,
  options: Parameters<typeof readReusePart>[1],
): ReturnType<typeof withSharedUsage> {
  return withSharedUsage(readReusePart(projectRoot, options), options);
}
