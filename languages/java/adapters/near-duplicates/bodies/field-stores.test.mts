import { beforeAll, describe, expect, it } from 'vitest';
import { javaParser, kotlinParser, type JvmParser } from '../test-support/parse-jvm.mts';
import { present } from '../tree/nodes.mts';
import { reportedSymbols } from '../tree/test-support/reported-symbols.mts';

const FIELDS = ['shop', 'lane', 'first', 'last', 'clock', 'limits'];
const PARAMETERS = 'String shop, Lane lane, int first, int last, Clock clock, Limits limits';
const SIGNATURE = '(String,Lane,int,int,Clock,Limits)';

let java: JvmParser | undefined;
let kotlin: JvmParser | undefined;

beforeAll(async () => {
  java = await javaParser();
  kotlin = await kotlinParser();
});

function classOf(name: string, statements: readonly string[]): string {
  return `package shop;
final class ${name} extends Base {
  ${name}(${PARAMETERS}) {
    ${statements.join('\n    ')}
  }
}
`;
}

function withOtherClock(statements: readonly string[]): string[] {
  return statements.map((statement) => statement.replace(/(?<=[=(].*)clock/u, 'timer'));
}

function reported(first: readonly string[], second = withOtherClock(first)) {
  return reportedSymbols(present(java), {
    'src/shop/Orders.java': classOf('Orders', first),
    'src/shop/Returns.java': classOf('Returns', second),
  });
}

function stored(valueOf: (field: string) => string = (field) => field): string[] {
  return FIELDS.map((field) => `this.${field} = ${valueOf(field)};`);
}

describe('constructors that only fill their fields', () => {
  it('are left alone when they store parameters and constants', () => {
    expect(reported(stored())).toEqual([]);
    expect(reported(stored(), [...stored(), 'open = true;'])).toEqual([]);
  });

  it('are left alone when a value is checked, copied or made on the way', () => {
    expect(reported(stored((field) => `Objects.requireNonNull(${field}, "${field}")`))).toEqual([]);
    expect(reported(stored(() => 'new ArrayList<>(clock)'))).toEqual([]);
  });

  it('are left alone when they pass values on to another constructor first', () => {
    const statements = ['super(shop, lane, Kind.PLAIN);', ...stored()];

    expect(reported(statements)).toEqual([]);
  });

  it('are left alone when they share only such lines', () => {
    const second = [...stored(), 'if (first > last) { throw new RangeException(first, last); }'];

    expect(reported(stored(), second)).toEqual([]);
  });

  it('are left alone in Kotlin', () => {
    const files = Object.fromEntries(
      ['Orders', 'Returns'].map((name) => [
        `src/shop/${name}.kt`,
        `package shop
class ${name} : Base {
  constructor(shop: String, lane: Lane, first: Int, last: Int) : super(shop) {
${(name === 'Orders' ? stored() : withOtherClock(stored())).join('\n')}
  }
}
`,
      ]),
    );

    expect(reportedSymbols(present(kotlin), files)).toEqual([]);
  });

  it.each([
    ['a condition', 'this.span = last > first ? last - first : 0;'],
    ['a calculation', 'this.span = (last - first) * limits.scale;'],
    ['a value put together from calls', 'this.span = Span.of(limits.lower(first), last);'],
    ['a call', 'register(shop, lane);'],
    ['a check', 'if (first > last) { throw new RangeException(first, last); }'],
  ])('are reported with %s', (_, statement) => {
    const statements = [...stored(), statement, statement.replace('span', 'range')];

    expect(reported(statements)).toEqual([`Returns.<init>${SIGNATURE}`]);
  });

  it('are reported when the shared lines stand inside a check', () => {
    const lines = stored((field) => `limits.of${field}(clock)`);
    const first = ['if (first > last) {', ...lines, 'audit.record(shop, lane);', '}'];
    const second = ['register(lane);', 'if (shop.isOpen(lane)) {', ...lines, '}'];

    expect(reported(first, second)).toEqual([`Returns.<init>${SIGNATURE}`]);
  });

  it('are reported when they stand in one class, where one can call the other', () => {
    const second = classOf('Orders', withOtherClock(stored()))
      .replace('Limits limits', 'Limits limits, Clock timer')
      .split('\n')
      .slice(2, -2);
    const file = classOf('Orders', stored()).replace(/\}\n$/u, `${second.join('\n')}\n}\n`);

    expect(reportedSymbols(present(java), { 'src/shop/Orders.java': file })).toEqual([
      'Orders.<init>(String,Lane,int,int,Clock,Limits,Clock)',
    ]);
  });

  it('do not speak for methods that fill fields', () => {
    const orders = classOf('Orders', stored()).replace('  Orders(', '  void reset(');
    const returns = classOf('Returns', withOtherClock(stored()));
    const files = {
      'src/shop/Orders.java': orders,
      'src/shop/Returns.java': returns.replace('  Returns(', '  void reset('),
    };

    expect(reportedSymbols(present(java), files)).toEqual([`Returns.reset${SIGNATURE}`]);
  });
});
