import { describe, expect, it } from 'vitest';
import { useRuleViews } from '../test-support/rule-views.mts';

const { decided } = useRuleViews();

function java(...lines: string[]): string[] {
  return decided(['class Rules {', ...lines, '}'].join('\n'), 'src/main/java/shop/Rules.java');
}

function kotlin(...lines: string[]): string[] {
  return decided(lines.join('\n'), 'src/main/kotlin/shop/Rules.kt');
}

describe('decided-condition on a coercion of the tested value', () => {
  it('reports Boolean.TRUE.equals under a test that already holds the value present and true', () => {
    expect(
      java(
        '  boolean on(Boolean x) {',
        '    if (x != null && x) { return Boolean.TRUE.equals(x); }',
        '    return false;',
        '  }',
      ),
    ).toEqual([
      '3: `Boolean.TRUE.equals(x)` is always true here: it is inside the `if (x != null && x)` on line 3',
    ]);
  });

  it('reports the coercion after a guard that returns when the value is absent or false', () => {
    expect(
      java(
        '  boolean on(Boolean x) {',
        '    if (x == null || !x) { return false; }',
        '    return Boolean.TRUE.equals(x);',
        '  }',
      ),
    ).toEqual([
      '4: `Boolean.TRUE.equals(x)` is always true here: line 3 returns when `x == null || !x` is true',
    ]);
  });

  it('reports the coercion in the arm of a conditional that the test decides', () => {
    expect(
      java(
        '  int pick(Boolean x) {',
        '    return x != null && x ? (Boolean.TRUE.equals(x) ? 1 : 2) : 3;',
        '  }',
      ),
    ).toEqual([
      '3: `Boolean.TRUE.equals(x)` is always true here: it is only reached when `x != null && x` is true',
    ]);
  });

  it.each([
    'o.on != null && o.on && reset() && Boolean.TRUE.equals(o.on)',
    'o.on == null || !o.on || reset() || Boolean.TRUE.equals(o.on)',
    'o.on != null && o.on ? show(reset(), Boolean.TRUE.equals(o.on)) : null',
    'on != null && on && reset() && Boolean.TRUE.equals(on)',
    'x != null && x ? show(x = other(), Boolean.TRUE.equals(x)) : null',
    'x != null && x && (x = other()) != null && Boolean.TRUE.equals(x)',
  ])('leaves the coercion alone after a change to the value: %s', (value) => {
    expect(java(`  Object on(Rules o, Boolean x) { return ${value}; }`)).toEqual([]);
  });

  it.each([
    [
      'reset() && o.on != null && o.on && Boolean.TRUE.equals(o.on)',
      'o.on',
      'the conditions before it decide it together',
    ],
    [
      'o.on != null && o.on ? show(Boolean.TRUE.equals(o.on), reset()) : null',
      'o.on',
      'it is only reached when `o.on != null && o.on` is true',
    ],
    [
      'o.on != null && o.on ? show(() -> reset(), Boolean.TRUE.equals(o.on)) : null',
      'o.on',
      'it is only reached when `o.on != null && o.on` is true',
    ],
    [
      'x != null && x && reset() && Boolean.TRUE.equals(x)',
      'x',
      'the conditions before it decide it together',
    ],
  ])('reports the coercion when nothing before it changes the value: %s', (value, name, reason) => {
    expect(java(`  Object on(Rules o, Boolean x) { return ${value}; }`)).toEqual([
      `2: \`Boolean.TRUE.equals(${name})\` is always true here: ${reason}`,
    ]);
  });

  it('leaves the coercion alone when the test leaves the value open', () => {
    expect(
      java(
        '  boolean on(Boolean x) {',
        '    if (x == null) { return false; }',
        '    return Boolean.TRUE.equals(x);',
        '  }',
      ),
    ).toEqual([]);
  });

  it('reports x == true under if (x == true) in Kotlin', () => {
    expect(
      kotlin(
        'fun on(x: Boolean?): Boolean {',
        '    if (x == true) return x == true',
        '    return false',
        '}',
      ),
    ).toEqual(['2: `x == true` is always true here: it is inside the `if (x == true)` on line 2']);
  });

  it('leaves x == true alone after a null test that does not decide it', () => {
    expect(
      kotlin(
        'fun on(x: Boolean?): Boolean {',
        '    if (x != null) return x == true',
        '    return false',
        '}',
      ),
    ).toEqual([]);
  });
});
