import { ROUND_TRIP_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { describe, expect, it } from 'vitest';
import { readRoundTripFindings } from './round-trips.mts';
import { PROJECT, useTempProjects } from '../test-support/temp-projects.mts';
import { roundTripMessage } from '../../../../../shared/rules/round-trips/round-trips.mts';
import { callUntyped } from '../../typed/java-values.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { findingFactory as untypedFindingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';

const JAVA_MAIN = {
  file: 'src/main/java/shop/Codec.java',
  text: `package shop;
public class Codec {
  public String toJson() { return ""; }
  public static Codec fromJson(String text) { return new Codec(); }
  public static String encode(int value) { return ""; }
  public static int decode(String text) { return 1; }
  String pack() { return ""; }
  public String unpack() { return ""; }
}
interface Format { String serialize(); Object deserialize(String text); }
`,
};
const KOTLIN_MAIN = {
  file: 'src/main/kotlin/shop/Order.kt',
  text: `package shop
class Order(val id: Int) {
  fun toJson(): String = "x"
  companion object { fun fromJson(text: String): Order = Order(1) }
}
fun encodeOrder(order: Order): String { return "" }
fun decodeOrder(text: String): Order = Order(1)
private fun dumpOrder(order: Order) = ""
fun loadOrder(text: String) = Order(1)
`,
};

type Source = { readonly file: string; readonly text: string };
type TestText = { readonly kotlin: boolean; readonly text: string };

const projectWith = useTempProjects('nitpicker-round-trips-');

function findings(main: readonly Source[], tests: readonly TestText[]) {
  const files: (readonly [string, string])[] = [
    ...main.map(({ file, text }) => [file, text] as const),
    ...tests.map(
      ({ kotlin, text }, index) =>
        [
          `src/test/${kotlin ? 'kotlin' : 'java'}/T${String(index)}.${kotlin ? 'kt' : 'java'}`,
          text,
        ] as const,
    ),
  ];
  return readRoundTripFindings(projectWith(Object.fromEntries<string>(files)), {
    projects: [PROJECT],
    kotlin: true,
  });
}

function summary(main: readonly Source[], tests: readonly TestText[]): string[] {
  return findings(main, tests).map(
    ({ rule, path, location, symbol }) => `${rule} ${path}:${String(location.line)} ${symbol}`,
  );
}

describe('UntestedRoundTrip', () => {
  it('reports each public pair of a class or file that no test calls on both sides', () => {
    const tests = [
      {
        kotlin: false,
        text: `package shop;
class CodecTest {
  @Test void encodes() { assertEquals("1", Codec.encode(1)); }
  @Test void decodes() { assertEquals(1, Codec.decode("1")); }
}
`,
      },
    ];

    expect(summary([JAVA_MAIN, KOTLIN_MAIN], tests)).toEqual([
      `${ROUND_TRIP_RULE} src/main/kotlin/shop/Order.kt:7 decodeOrder`,
      `${ROUND_TRIP_RULE} src/main/kotlin/shop/Order.kt:4 Order.fromJson`,
      `${ROUND_TRIP_RULE} src/main/java/shop/Codec.java:4 Codec.fromJson`,
      `${ROUND_TRIP_RULE} src/main/java/shop/Codec.java:6 Codec.decode`,
    ]);
  });

  it('skips the marshal and unmarshal callbacks of an adapter type, but not those of other types', () => {
    const adapter = {
      file: 'src/main/java/shop/MoneyAdapter.java',
      text: `package shop;
public class MoneyAdapter extends XmlAdapter<String, Money> {
  public String marshal(Money money) { return ""; }
  public Money unmarshal(String text) { return null; }
}
`,
    };
    const codec = {
      file: 'src/main/java/shop/MoneyCodec.java',
      text: `package shop;
public class MoneyCodec {
  public String marshal(Money money) { return ""; }
  public Money unmarshal(String text) { return null; }
}
`,
    };

    expect(summary([adapter, codec], [])).toEqual([
      `${ROUND_TRIP_RULE} src/main/java/shop/MoneyCodec.java:4 MoneyCodec.unmarshal`,
    ]);
    const named = {
      file: 'src/main/java/shop/RateCodec.java',
      text: `package shop;
@Converter public class RateCodec<T extends Converter> extends Base<Converter> {
  public String marshal(Rate rate) { return ""; }
  public Rate unmarshal(String text) { return null; }
}
`,
    };
    expect(summary([named], [])).toHaveLength(1);
  });

  it('names both halves, the allowed form and the exception route', () => {
    const [found] = findings([JAVA_MAIN], []);

    expect(found?.message).toBe(
      fieldOf(
        callUntyped(untypedFindingFactory(), {
          rule: ROUND_TRIP_RULE,
          file: JAVA_MAIN.file,
          line: 1,
          message: roundTripMessage({
            first: 'Codec.toJson',
            second: 'Codec.fromJson',
            example: 'assertEquals(value, Codec.fromJson(value.toJson()))',
          }),
        }),
        'message',
      ),
    );
  });

  it('accepts a JUnit, nested or Kotest test that calls both, also through a helper', () => {
    const tests = [
      {
        kotlin: false,
        text: `package shop;
class CodecTest {
  @Nested class Json {
    @ParameterizedTest void roundTrips(Codec codec) { assertEquals(codec, Codec.fromJson(codec.toJson())); }
  }
  @Test void tokens() { assertEquals(1, trip(1)); }
  private int trip(int value) { return Codec.decode(Codec.encode(value)); }
}
`,
      },
      {
        kotlin: true,
        text: `package shop
class OrderSpec : StringSpec({
  "orders" { decodeOrder(encodeOrder(Order(1))) shouldBe Order(1) }
})
class OrderTest {
  @Test fun json() { assertEquals(1, Order.fromJson(Order(1).toJson()).id) }
}
`,
      },
    ];

    expect(summary([JAVA_MAIN, KOTLIN_MAIN], tests)).toEqual([]);
  });

  it('scans nested types, skips toString and fromString and sees JUnit 3 and qualified tests', () => {
    const main = {
      file: 'src/main/java/shop/Money.java',
      text: `package shop;
public class Money {
  public String toString() { return ""; }
  public static Money fromString(String text) { return new Money(); }
  public static class Wire {
    public static String marshal(Money money) { return ""; }
    public static Money unmarshal(String text) { return new Money(); }
  }
  public static class Token {
    public static String escape(String text) { return text; }
    public static String unescape(String text) { return text; }
  }
}
`,
    };
    const tests = [
      {
        kotlin: false,
        text: `package shop;
public class MoneyTest extends TestCase {
  public void testWire() { check(new Money()); }
  private void check(Money money) { assertEquals(money, trip(money)); }
  private Money trip(Money money) { return Money.Wire.unmarshal(Money.Wire.marshal(money)); }
}
`,
      },
    ];

    expect(summary([main], tests)).toEqual([
      `${ROUND_TRIP_RULE} src/main/java/shop/Money.java:11 Money.Token.unescape`,
    ]);
    expect(
      summary(
        [main],
        [
          {
            kotlin: false,
            text: `class TokenTest {
  @org.junit.jupiter.api.Test void tokens() { Money.Token.unescape(Money.Token.escape("a")); }
}
`,
          },
        ],
      ),
    ).toEqual([`${ROUND_TRIP_RULE} src/main/java/shop/Money.java:7 Money.Wire.unmarshal`]);
  });
});
