import { fieldsOf, listOf } from '../../../../../../shared/values/readers.mts';
import { fixesOnEngine } from '../../engine/engine-requests.mts';
import type { RuleTests } from './answers/engine-case.mts';

export function offersOnEngine(rule: string): boolean {
  return fixesOnEngine(`nitpicker/${rule}`);
}

function withoutSuggestions(error: unknown): unknown {
  const { suggestions: _suggestions, ...rest } = fieldsOf(error);
  return typeof error === 'string' || error instanceof RegExp ? error : rest;
}

export function testsWithoutOffers(tests: RuleTests): RuleTests {
  const invalid = tests.invalid.map((test) => {
    const { output: _output, ...rest } = test;
    const { errors } = test;
    return {
      ...rest,
      errors: Array.isArray(errors) ? listOf(errors).map(withoutSuggestions) : errors,
    };
  });
  return { valid: tests.valid, invalid: invalid as RuleTests['invalid'] };
}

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
