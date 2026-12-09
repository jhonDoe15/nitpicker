import { describe, expect, it } from 'vitest';
import { KOTLIN_EXCEPTION_RULES } from '../../adapters/kotlin/kotlin-options.mts';
import EXCEPTION_RULES from './kotlin-exception-rules.json' with { type: 'json' };
import { validateKotlinOptions } from './kotlin-exceptions.mts';
import { withKotlinRuleAliases } from './kotlin-settings.mts';

describe('kotlin-exception-rules.json', () => {
  it('lists the Kotlin rules with exceptions in the order the rule code does', () => {
    expect(EXCEPTION_RULES).toEqual(KOTLIN_EXCEPTION_RULES);
  });
});

describe('validateKotlinOptions', () => {
  it('leaves entries without a rule to the general exceptions check and accepts Kotlin rules', () => {
    const config = {
      preset: 'kotlin',
      exceptions: [
        'detekt.style.MagicNumber',
        null,
        { rule: '' },
        { rule: 'detekt.style.MagicNumber' },
      ],
    };

    expect(() => {
      validateKotlinOptions(config);
    }).not.toThrow();
  });

  it('rejects a rule that neither the Kotlin nor the Java tools have exceptions for', () => {
    const config = { preset: 'kotlin', exceptions: [{ rule: 'nope/Rule', paths: ['a.kt'] }] };

    expect(() => {
      validateKotlinOptions(config);
    }).toThrow(/"exceptions\[0\]\.rule" is "nope\/Rule", which is not a rule with exceptions/u);
  });
});

describe('withKotlinRuleAliases', () => {
  it('renames only the entries that use an old rule name', () => {
    const kept = { rule: 'detekt.style.MagicNumber', paths: ['a.kt'] };
    const config = {
      preset: 'kotlin',
      exceptions: [kept, { rule: 7 }, { rule: 'kotlin-source/IoCallInLoop', paths: ['b.kt'] }],
    };

    expect(withKotlinRuleAliases(config)).toEqual({
      preset: 'kotlin',
      exceptions: [kept, { rule: 7 }, { rule: 'effects/IoCallInLoop', paths: ['b.kt'] }],
    });
  });
});
