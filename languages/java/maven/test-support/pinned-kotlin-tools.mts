import { textOf } from '../../../../shared/values/readers.mts';
import { readPinnedTools } from '../../catalog/java-build.mts';
import type { KotlinPinned } from '../kotlin/tools/kotlin-dependencies.mts';

export function pinnedKotlinTools(): KotlinPinned {
  const pinned = readPinnedTools();
  function pin(name: string): string {
    return textOf(pinned[name]);
  }
  return {
    ktlint: pin('ktlint'),
    ktfmt: pin('ktfmt'),
    kotlinCompiler: pin('kotlinCompiler'),
    detekt: pin('detekt'),
    detektKotlin: pin('detektKotlin'),
  };
}
