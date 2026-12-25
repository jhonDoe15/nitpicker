import { describe, expect, it } from 'vitest';
import { lineOf, scanKotlinSource } from '../typed/typed-scan.mts';
import { reactorBlocksWithoutTimeout } from '../futures/unbounded-waits.mts';

const HEAD = ['import reactor.core.publisher.Mono', '', 'class Prices(val client: WebClient) {'];
const FIRST = HEAD.length + 1;

function lines(...body: string[]): number[] {
  const text = `${[...HEAD, ...body, '}'].join('\n')}\n`;
  const scanned = scanKotlinSource(text);
  return reactorBlocksWithoutTimeout(scanned).map(({ offset }) => lineOf(scanned, offset));
}

describe('a blocking wait and the timeout of its publisher', () => {
  it.each([
    ['right before the wait', ['    fun a(m: Mono<String>) = m.timeout(LIMIT).block()']],
    [
      'before local steps',
      [
        '    fun a(m: Mono<String>) = m',
        '        .timeout(Duration.ofSeconds(5))',
        '        .map { it.trim() }',
        '        .onErrorReturn("none")',
        '        .block()',
      ],
    ],
    [
      'in a variable',
      [
        '    fun a(m: Mono<String>): String? {',
        '        val limited: Mono<String> = m.timeout(LIMIT)',
      ].concat('        return limited.block()', '    }'),
    ],
    [
      'inside an argument of another call',
      ['    fun a(m: Mono<String>) = println(m.timeout(LIMIT).block())'],
    ],
    ['after a closing brace', ['    fun a(m: Mono<String>) { b() }; m.timeout(LIMIT).block()']],
    [
      'in a helper',
      [
        '    fun a(sku: String): String? = remote(sku).toMono().block()',
        '    private fun remote(sku: String): Mono<String> =',
        '        client.get().uri(sku).retrieve().bodyToMono<String>()',
        '            .timeout(LIMIT)',
      ],
    ],
  ])('passes a limit %s', (_name, body) => {
    expect(lines(...body)).toEqual([]);
  });

  it.each([
    ['no limit', '    fun a(m: Mono<String>) = m.map { it.trim() }.block()'],
    ['more remote work', '    fun a(m: Mono<String>) = m.timeout(LIMIT).flatMap { b(it) }.block()'],
    [
      'a limit on an inner call',
      '    fun a(m: Mono<String>) = m.flatMap { b(it).timeout(LIMIT) }.block()',
    ],
    [
      'another publisher as the limit',
      '    fun a(m: Mono<String>) = m.timeout(Mono.never<Int>()).block()',
    ],
    [
      'a helper without a body here',
      '    fun a(m: Mono<String>) = Mono.zip(m, b()).block()\n    abstract fun b(): Mono<String>',
    ],
    ['a publisher in parentheses', '    fun a() = (Mono.just(1)).block()'],
    [
      'two helpers of one name',
      '    fun a() = b(1).toMono().block()\n    fun b(n: Int) = c().timeout(LIMIT)\n    fun b(s: String) = c()',
    ],
  ])('reports %s', (_name, body) => {
    expect(lines(body)).toEqual([FIRST]);
  });

  it('does not pick between two values of one name', () => {
    expect(
      lines(
        '    fun a(m: Mono<String>) { val one: Mono<String> = m.timeout(LIMIT) }',
        '    fun b(m: Mono<String>) { val one: Mono<String> = m',
        '        one.block() }',
      ),
    ).toEqual([FIRST + 2]);
  });

  it('answers quickly for a chain of 200 calls', () => {
    const steps = '.map { it.trim().let { text -> text } }'.repeat(200);
    const started = performance.now();

    expect(lines(`    fun a(m: Mono<String>) = m.timeout(LIMIT)${steps}.block()`)).toEqual([]);
    expect(lines(`    fun a(m: Mono<String>) = m${steps}.block()`)).toEqual([FIRST]);
    expect(performance.now() - started).toBeLessThan(1000);
  });
});
