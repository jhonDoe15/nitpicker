import { resolveLayoutFor } from '../../../languages/typescript/preset/layout.mts';
import { objectOf } from '../../../shared/values/readers.mts';
import { languageLayoutRoots } from '../../languages/descriptors.mts';

export function layoutRoots({
  headPolicy,
  headProjectRoot,
}: {
  readonly headPolicy: unknown;
  readonly headProjectRoot: string;
}): string[] {
  const layout: { readonly sourceRoots: readonly string[]; readonly testRoots: readonly string[] } =
    resolveLayoutFor(objectOf(headPolicy));
  return [
    ...layout.sourceRoots,
    ...layout.testRoots,
    ...languageLayoutRoots({ headPolicy, headProjectRoot }),
  ];
}
