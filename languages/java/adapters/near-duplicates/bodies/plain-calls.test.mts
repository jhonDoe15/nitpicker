import { beforeAll, describe, expect, it } from 'vitest';
import { javaParser, kotlinParser, type JvmParser } from '../test-support/parse-jvm.mts';
import { present } from '../tree/nodes.mts';
import { reportedSymbols } from '../tree/test-support/reported-symbols.mts';

let java: JvmParser | undefined;
let kotlin: JvmParser | undefined;

beforeAll(async () => {
  java = await javaParser();
  kotlin = await kotlinParser();
});

function reportedJava(first: string, second: string): (string | undefined)[] {
  return reportedSymbols(present(java), {
    'src/shop/Orders.java': `package shop;\nfinal class Orders {\n${first}\n}\n`,
    'src/shop/Returns.java': `package shop;\nfinal class Returns {\n${second}\n}\n`,
  });
}

function reportedKotlin(first: string, second: string): (string | undefined)[] {
  return reportedSymbols(present(kotlin), {
    'src/shop/Orders.kt': `package shop\nclass Orders {\n${first}\n}\n`,
    'src/shop/Returns.kt': `package shop\nclass Returns {\n${second}\n}\n`,
  });
}

function command(name: string, keyword: string, more = ''): string {
  return `  Command<Long> ${name}(byte[] key, byte[] group, long start, long end) {
    return new Command<>(arguments(${keyword}).key(key).add(group, (Object) start, end, 1)${more}
        .addAll(new byte[] {1, 2}, Keywords.LIMIT), Builders.LONG, Command.class);
  }`;
}

function claim(result: string): string {
  return `  boolean claim(String shop, String lane, int first, int last, Clock clock) {
    ${result}
  }`;
}

const CALL = 'lanes.claim(shop, lane, first, last, clock, limits.of(shop, lane), owners.of(shop));';

function guarded(handler: string, after = ''): string {
  return claim(`try {
      return ${CALL}
    } catch (LaneException failure) {
      ${handler}
    }${after}`);
}

describe('copies that only pass on one call', () => {
  it('are left alone when a call, a cast, a constant or a new array is the argument', () => {
    expect(reportedJava(command('count', 'ZCOUNT'), command('drop', 'ZDROP'))).toEqual([]);
  });

  it('are left alone when the call stands as a statement', () => {
    const body = claim(CALL).replace('boolean', 'void');

    expect(reportedJava(body, body.replace('lanes.', 'gates.'))).toEqual([]);
  });

  it('are left alone in Kotlin, with named arguments and a call on a value that may be null', () => {
    const body = `  fun claim(shop: String, lane: String, first: Int, last: Int): Lane {
    return lanes?.claim(shop, lane, first = first, last = last, limits.of(shop, lane), owners.of(shop), 1)!!
  }`;

    expect(reportedKotlin(body, body.replace('lanes?', 'gates?'))).toEqual([]);
  });

  it('are left alone in a `try` whose handler only throws, returns or logs', () => {
    const rethrown = guarded('throw new ShopException("no lane", failure);');
    const logged = guarded('log.warn("no lane", failure);\n      return false;');

    expect(reportedJava(rethrown, rethrown.replace('lanes.', 'gates.'))).toEqual([]);
    expect(reportedJava(logged, logged.replace('lanes.', 'gates.'))).toEqual([]);
  });

  it('are reported when the handler decides something', () => {
    const decides = guarded(
      'if (failure.isLate()) { return lanes.retry(shop); }\n      throw new ShopException(failure);',
    );
    const chooses = guarded('return failure.isLate() ? lanes.retry(shop) : lanes.isOpen(lane);');

    expect(reportedJava(decides, decides.replace('lanes.claim', 'gates.claim'))).toEqual([
      'Returns.claim(String,String,int,int,Clock)',
    ]);
    expect(reportedJava(chooses, chooses.replace('lanes.claim', 'gates.claim'))).toEqual([
      'Returns.claim(String,String,int,int,Clock)',
    ]);
  });

  it('are reported when a `finally` cleans up', () => {
    const cleaned = guarded(
      'throw new ShopException("no lane", failure);',
      ' finally {\n      lanes.release(shop, lane);\n    }',
    );

    expect(reportedJava(cleaned, cleaned.replace('lanes.claim', 'gates.claim'))).toEqual([
      'Returns.claim(String,String,int,int,Clock)',
    ]);
  });

  it.each([
    'return lanes.claim(shop + "/" + lane, first * 2 + 1, last - 1, clock, limits.of(shop, lane));',
    'return lanes.claim(shop, lane, last > first ? last : first, clock, limits.of(shop, lane), 1, 2, 3);',
    'return lanes.claim(shop, lane, !limits.isFull(shop, lane), first, last, clock, owners.of(shop));',
    'return lanes.claim(shop, lane, clock, part -> part.isOpen(first, last, limits.of(shop, lane)));',
    `return first >= '0' && first <= '9' || first >= 'a' && first <= 'f' || last >= 'A' && last <= 'F';`,
  ])('are reported when one statement holds logic: %s', (statement) => {
    expect(reportedJava(claim(statement), claim(statement))).toEqual([
      'Returns.claim(String,String,int,int,Clock)',
    ]);
  });

  it('are reported when two equal copies build a value from several calls', () => {
    const body = claim(
      'return lanes.find(String.valueOf(shop).toUpperCase(Locale.ROOT)).isOpen(lane, first, last);',
    );

    expect(reportedJava(body, body)).toEqual(['Returns.claim(String,String,int,int,Clock)']);
    expect(reportedJava(body, body.replace('lanes.', 'gates.'))).toEqual([]);
  });

  it('are reported when they put a value together with a long chain of calls', () => {
    const count = command('count', 'ZCOUNT', '.add(Keywords.STORE)');
    const drop = command('drop', 'ZDROP', '.add(Keywords.STORE)');

    expect(reportedJava(count, drop)).toEqual(['Returns.drop(byte[],byte[],long,long)']);
  });

  it('are reported when only the class of a called member of their own differs', () => {
    const fetch = `  static final int LIMIT = 10;
  static Rows select(String shop, int limit) { return null; }
  static Rows all(Rows rows) { return rows; }
${claim('return all(select(String.valueOf(shop), LIMIT)).isOpen(lane, first, last, clock, LIMIT);')}`;
    const imported = fetch.replace('static Rows all(Rows rows) { return rows; }', '');

    expect(reportedJava(fetch, fetch)).toEqual(['Returns.claim(String,String,int,int,Clock)']);
    expect(reportedJava(fetch, fetch.replaceAll('select(', 'choose('))).toEqual([]);
    expect(reportedJava(fetch, imported)).toEqual([]);
  });

  it('are reported when a second statement stands beside the call', () => {
    const body = claim(`audit.record(shop, lane);\n    return ${CALL}`);

    expect(reportedJava(body, body)).toEqual(['Returns.claim(String,String,int,int,Clock)']);
  });
});
