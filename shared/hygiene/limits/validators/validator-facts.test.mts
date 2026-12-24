import { describe, expect, it } from 'vitest';
import type { Fact } from '../fact-types.mts';
import { schemaObjectFacts } from './schema-objects.mts';
import { springValidatorFacts } from './spring-validator.mts';

function summary(facts: readonly Fact[]): unknown[] {
  return facts.map(({ label, line, bounds }) => [label, line, bounds]);
}

describe('validation bounds of schema objects', () => {
  it('reads string rules, number rules and unresolved limits, and skips unbounded fields', () => {
    const facts = schemaObjectFacts(
      'user.ts',
      [
        'const User = z.object({',
        '  ...base,',
        '  name: z.string().min(2).max(9).maxValue(1),',
        '  code: z.string().length(4),',
        '  slug: z.string().regex(/^a{3}$/),',
        '  age: z.number().int().min(1).max(120),',
        '  note: z.string().max(LIMIT),',
        '  nick: z.string(),',
        '});',
      ].join('\n'),
    );

    expect(summary(facts)).toEqual([
      ['User.name', 3, { unresolved: false, max: 9, min: 2, maximum: undefined }],
      ['User.code', 4, { unresolved: false, max: 4, min: 4, maximum: undefined }],
      ['User.slug', 5, { unresolved: false, max: 3, min: 3, maximum: undefined }],
      ['User.age', 6, { unresolved: false, max: undefined, min: undefined, maximum: 120 }],
      ['User.note', 7, { unresolved: true, max: undefined, min: undefined, maximum: undefined }],
    ]);
  });
});

describe('length checks of a Spring validator', () => {
  it('takes the maximum of rejecting comparisons on getters, properties and locals', () => {
    const facts = springValidatorFacts(
      'OwnerValidator.kt',
      [
        'class OwnerValidator : Validator {',
        '  override fun supports(type: Class<*>) = type.isAssignableFrom(Owner.class)',
        '  override fun validate(target: Any, errors: Errors) {',
        '    val nick = owner.nickName',
        '    if (nick.length > 8) reject()',
        '    if (owner.getCity().length() >= 6) reject()',
        '    if (owner.street.length > 7) reject()',
        '    if (owner.zip.length < 2) reject()',
        '    if (other.length > 3) reject()',
        '  }',
        '}',
      ].join('\n'),
    );

    expect(summary(facts)).toStrictEqual([
      ['Owner.nickName', 5, { max: 8 }],
      ['Owner.city', 6, { max: 5 }],
      ['Owner.street', 7, { max: 7 }],
    ]);
  });

  it('finds the validated class from an equality check', () => {
    const facts = springValidatorFacts(
      'PetValidator.java',
      'class PetValidator implements Validator {\n  boolean supports(Class<?> c) { return Pet.class.equals(c); }\n  void v() { if (pet.getName().length() > 4) {} }\n}\n',
    );

    expect(summary(facts)).toStrictEqual([['Pet.name', 3, { max: 4 }]]);
  });

  it('reads nothing from a validator that names no class', () => {
    expect(
      springValidatorFacts('V.java', 'class V implements Validator { int n = a.length() > 1; }'),
    ).toEqual([]);
  });
});
