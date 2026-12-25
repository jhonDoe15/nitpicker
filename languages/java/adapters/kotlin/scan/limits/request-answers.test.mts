import { describe, expect, it } from 'vitest';
import { type Check, type Ruled, lineOf, scanKotlinSource } from '../typed/typed-scan.mts';
import { httpWithoutTimeout as untypedHttpWithoutTimeout } from '../security/clients.mts';

const httpWithoutTimeout: Check<Ruled> = untypedHttpWithoutTimeout;
const REQUEST = '    val request = HttpRequest.newBuilder(uri).build()';

function lines(source: string[]): number[] {
  const text = `${source.join('\n')}\n`;
  const scanned = scanKotlinSource(text);
  return httpWithoutTimeout(scanned).map(({ offset }) => lineOf(scanned, offset));
}

function inFunction(...body: string[]): string[] {
  return ['fun quote(uri: URI): String {', ...body, '}'];
}

describe('a request without a timeout and the wait for its answer', () => {
  it.each([
    [
      'a limit on the answer',
      inFunction(
        REQUEST,
        '    return http.sendAsync(request, ofString()).orTimeout(5, SECONDS).join().body()',
      ),
    ],
    [
      'a limit after a lambda',
      inFunction(
        REQUEST,
        '    return http.sendAsync(request, ofString())',
        '        .thenApply { it.body() }',
        '        .handle(executor) { body, _ -> body }',
        '        .completeOnTimeout("", 5, SECONDS)',
        '        .join()',
      ),
    ],
    [
      'a wait of five seconds',
      inFunction(
        '    return http.sendAsync(HttpRequest.newBuilder(uri).build(), ofString()).get(5, SECONDS).body()',
      ),
    ],
    [
      'a wait of five seconds on a variable',
      inFunction(
        REQUEST,
        '    val answer = http.sendAsync(request, ofString())',
        '    return answer.get(5, SECONDS).body()',
      ),
    ],
    [
      'an answer returned to the caller',
      [
        'fun quote(uri: URI): CompletableFuture<HttpResponse<String>> {',
        REQUEST,
        '    return http.sendAsync(request, ofString())',
        '}',
      ],
    ],
    [
      'an answer returned by an expression body',
      [
        'fun quote(uri: URI): CompletableFuture<HttpResponse<String>> =',
        '    http.sendAsync(HttpRequest.newBuilder(uri).build(), ofString())',
      ],
    ],
    [
      'a limit on a later step kept in its own variable',
      inFunction(
        REQUEST,
        '    val answer = http.sendAsync(request, ofString())',
        '    val body = answer.thenApply { it.body() }',
        '    return body.get(5, SECONDS)',
      ),
    ],
    [
      'a request that is also logged and read',
      inFunction(
        REQUEST,
        '    log.info("send {}", request)',
        '    log.info(request.uri())',
        '    return http.sendAsync(request, ofString()).get(5, SECONDS).body()',
      ),
    ],
    [
      'an answer awaited inside withTimeout',
      inFunction(
        REQUEST,
        '    return withTimeout(5_000) {',
        '        http.sendAsync(request, ofString()).await().body()',
        '    }',
      ),
    ],
  ])('passes %s', (_name, source) => {
    expect(lines(source)).toEqual([]);
  });

  it.each([
    ['a blocking send', inFunction(REQUEST, '    return http.send(request, ofString()).body()')],
    [
      'a join without a limit',
      inFunction(REQUEST, '    return http.sendAsync(request, ofString()).join().body()'),
    ],
    [
      'a get without a limit on a variable',
      inFunction(
        REQUEST,
        '    val answer = http.sendAsync(request, ofString())',
        '    return answer.get().body()',
      ),
    ],
    [
      'a limited answer beside a blocking send',
      inFunction(
        REQUEST,
        '    http.sendAsync(request, ofString()).orTimeout(5, SECONDS)',
        '    return http.send(request, ofString()).body()',
      ),
    ],
    [
      'an answer awaited without a limit',
      inFunction(REQUEST, '    return http.sendAsync(request, ofString()).await().body()'),
    ],
    [
      'a result kept in a variable and returned',
      inFunction(
        REQUEST,
        '    val answer = http.sendAsync(request, ofString()).join()',
        '    return parse(answer)',
      ),
    ],
    [
      'a map read after the wait',
      inFunction(
        REQUEST,
        '    return http.sendAsync(request, ofString()).join().headers().map().get("a")',
      ),
    ],
    ['a request handed to a helper', inFunction(REQUEST, '    return load(request)')],
    ['a request that is never sent', inFunction(REQUEST, '    return ""')],
  ])('reports %s', (_name, source) => {
    expect(lines(source)).toEqual([2]);
  });

  it('follows a request kept in a property of the file', () => {
    const request = 'val request = HttpRequest.newBuilder(uri).build()';
    const send = 'val answer = http.sendAsync(request, ofString())';

    expect(lines([request, `${send}.orTimeout(5, SECONDS)`])).toEqual([]);
    expect(lines([request, `${send}.join()`])).toEqual([1]);
  });

  it('answers quickly for one request variable and one answer variable used again', () => {
    const again = Array.from({ length: 40 }, () => [
      '    request = HttpRequest.newBuilder(uri).build()',
      '    answer = http.sendAsync(request, ofString())',
      '    answer.get(5, SECONDS)',
    ]);
    const started = performance.now();
    lines(
      inFunction(REQUEST, '    var answer = http.sendAsync(request, ofString())', ...again.flat()),
    );

    expect(performance.now() - started).toBeLessThan(1000);
  });

  it('answers quickly for a long chain and many uses', () => {
    const steps = '.thenApply { it }'.repeat(200);
    const sends = Array.from(
      { length: 40 },
      () => `    if (again) http.sendAsync(request, ofString())${steps}.orTimeout(5, SECONDS)`,
    );
    const started = performance.now();

    expect(lines(inFunction(REQUEST, ...sends))).toEqual([]);
    expect(performance.now() - started).toBeLessThan(1000);
  });
});
