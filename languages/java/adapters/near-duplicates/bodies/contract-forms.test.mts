import { beforeAll, describe, expect, it } from 'vitest';
import { javaParser, type JvmParser } from '../test-support/parse-jvm.mts';
import { present } from '../tree/nodes.mts';
import { reportedSymbols } from '../tree/test-support/reported-symbols.mts';

let parse: JvmParser | undefined;

beforeAll(async () => {
  parse = await javaParser();
});

function classOf(name: string, result: string): string {
  return `package shop;
final class ${name} {
  public boolean equals(Object other) {
    if (this == other) { return true; }
    if (other == null || getClass() != other.getClass()) { return false; }
    ${name} that = (${name}) other;
    return ${result};
  }
}
`;
}

function reported(left: string, right: string): (string | undefined)[] {
  return reportedSymbols(present(parse), {
    'src/shop/Order.java': classOf('Order', left),
    'src/shop/Parcel.java': classOf('Parcel', right),
  });
}

describe('equals methods that compare their fields in different forms', () => {
  const plain = 'Objects.equals(lane, that.lane)';

  it.each([
    ['the method of the field', 'weight.equals(that.weight)'],
    ['an array comparison', 'Arrays.equals(weights, that.weights)'],
    ['an operator', 'weight == that.weight'],
    ['a wrapper type', 'Double.compare(weight, that.weight) == 0'],
    ['an order', 'weight.compareTo(that.weight) == 0'],
    ['a getter', 'Objects.equals(getWeight(), that.getWeight())'],
    ['a null check', 'weight == null ? that.weight == null : weight.equals(that.weight)'],
    ['the argument first', 'that.weight.equals(weight)'],
  ])('are left alone when one uses %s', (_, form) => {
    expect(reported(plain, form)).toEqual([]);
  });

  it.each([
    ['a form of its own', 'weight.equalsIgnoreCase(that.weight)'],
    ['a helper of the project', 'Weights.equals(weight, that.weight)'],
    ['another field', 'weight.equals(that.limit)'],
  ])('are still reported when one uses %s', (_, form) => {
    expect(reported(plain, form)).toEqual(['Parcel.equals(Object)']);
  });

  it('are still reported when both allow a tolerance', () => {
    const near = 'Math.abs(weight - that.weight) < 0.001';

    expect(reported(near, near.replace('0.001', '0.1'))).toEqual(['Parcel.equals(Object)']);
  });

  it('are still reported when both classes have one name, because the class is the copy', () => {
    const files = {
      'src/shop/Order.java': classOf('Order', plain),
      'src/depot/Order.java': classOf('Order', plain).replace('lane, that.lane', 'gate, that.gate'),
    };

    expect(reportedSymbols(present(parse), files)).toEqual(['Order.equals(Object)']);
  });
});
