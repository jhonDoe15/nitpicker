import { fieldsOf, listOf } from '../../../../../../shared/values/readers.mts';
import type { RuleTests } from './answers/engine-case.mts';

function outputsOf(value: unknown): readonly unknown[] {
  return Array.isArray(value) ? listOf(value) : [value];
}

export function outputsIn({ invalid }: RuleTests): ReadonlySet<unknown> {
  return new Set(
    invalid.flatMap((test) => [
      ...outputsOf(test.output),
      ...listOf(test.errors).flatMap((error) =>
        listOf(fieldsOf(error)['suggestions']).map((offer) => fieldsOf(offer)['output']),
      ),
    ]),
  );
}
