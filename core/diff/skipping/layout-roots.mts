import { objectOf } from '../../../shared/values/readers.mts';
import { languageLayoutRoots } from '../../languages/descriptors.mts';
import { typescriptRuntime } from '../../languages/typescript-runtime.mts';

export function layoutRoots({
  headPolicy,
  headProjectRoot,
}: {
  readonly headPolicy: unknown;
  readonly headProjectRoot: string;
}): string[] {
  const layout: { readonly sourceRoots: readonly string[]; readonly testRoots: readonly string[] } =
    typescriptRuntime.resolveLayoutFor(objectOf(headPolicy));
  return [
    ...layout.sourceRoots,
    ...layout.testRoots,
    ...languageLayoutRoots({ headPolicy, headProjectRoot }),
  ];
}
