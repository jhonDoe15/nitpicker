import { describe, expect, it } from 'vitest';
import { lineOf, scanKotlinSource } from '../../kotlin-source.mts';
import { timeUnitMismatches } from './time-units.mts';
import { kotlinTokens } from './kotlin-tokens.mts';

function found(lines: string[], imports: string[] = []) {
  const header = imports.map((line) => `${line}\n`).join('');
  const source = `${header}class Sessions {\n${lines.map((line: string) => `    ${line}`).join('\n')}\n}\n`;
  const scanned = scanKotlinSource(source);
  return timeUnitMismatches(scanned).map(
    ({ offset }) => lineOf(scanned, offset) - imports.length - 1,
  );
}

function messages(lines: string[]) {
  return timeUnitMismatches(scanKotlinSource(lines.join('\n'))).map(({ message }) => message);
}

describe('timeUnitMismatches', () => {
  it.each([
    [
      'millis compared with seconds',
      'fun expired(lastSeen: Long, realm: Realm) = System.currentTimeMillis() - realm.maxDeltaTimeSeconds > lastSeen',
    ],
    [
      'a getter in seconds added to millis',
      'fun at(ttl: Realm) = Instant.now().toEpochMilli() + ttl.getMaxAgeSeconds()',
    ],
    ['nanos against millis', 'fun late(timeoutMillis: Long) = System.nanoTime() > timeoutMillis'],
    [
      'a whole-seconds duration against millis',
      'fun late(elapsed: Duration, limitMs: Long) = elapsed.inWholeSeconds > limitMs',
    ],
    [
      'a field in millis set from seconds',
      'fun lock(text: String) { lockWaitTimeoutMillis = parseDuration(text).toSeconds() }',
    ],
    ['a val in millis from seconds', 'val timeoutMs: Long = config.timeoutSeconds'],
    [
      'an argument to Thread.sleep in seconds',
      'fun pause(pauseSeconds: Long) { Thread.sleep(pauseSeconds) }',
    ],
    ['seconds into Duration.ofMillis', 'fun ttl(ttlSeconds: Long) = Duration.ofMillis(ttlSeconds)'],
    [
      'a millis value next to TimeUnit.SECONDS',
      'fun stop(timeoutMs: Long) = pool.awaitTermination(timeoutMs, TimeUnit.SECONDS)',
    ],
    [
      'TimeUnit.SECONDS.toMillis of millis',
      'fun ms(timeoutMs: Long) = TimeUnit.SECONDS.toMillis(timeoutMs)',
    ],
    [
      'a named argument of another unit',
      'fun open(ttlSeconds: Long) = connect(timeoutMs = ttlSeconds)',
    ],
    ['delay with seconds', 'suspend fun pause(retrySeconds: Long) { delay(retrySeconds) }'],
    ['a millisecond name stored as seconds', 'val elapsedSecs = elapsedMs'],
    [
      'a local val keeps the unit of its clock',
      'fun stale(limitSeconds: Long): Boolean {\n        val now = System.currentTimeMillis()\n        return now > limitSeconds\n    }',
    ],
  ])('flags %s', (_name, line) => {
    expect(found([line])).toHaveLength(1);
  });

  it.each([
    [
      'converted seconds',
      'fun at(ttlSeconds: Long) = System.currentTimeMillis() + ttlSeconds * 1000',
    ],
    [
      'TimeUnit conversion',
      'fun at(ttlSeconds: Long) = System.currentTimeMillis() + TimeUnit.SECONDS.toMillis(ttlSeconds)',
    ],
    [
      'the same unit',
      'fun left(timeoutMs: Long, startedMs: Long) = timeoutMs - (System.currentTimeMillis() - startedMs)',
    ],
    [
      'seconds into Duration.ofSeconds',
      'fun ttl(ttlSeconds: Long) = Duration.ofSeconds(ttlSeconds)',
    ],
    [
      'a matching TimeUnit',
      'fun stop(timeoutMs: Long) = pool.awaitTermination(timeoutMs, TimeUnit.MILLISECONDS)',
    ],
    [
      'a millis field from millis',
      'fun lock(text: String) { lockWaitTimeoutMillis = parseDuration(text).toMillis() }',
    ],
    ['words that only end like a unit', 'fun count(items: Int, atoms: Int) = items + atoms'],
    [
      'flags named with a unit',
      'fun differ(showSeconds: Boolean, showMs: Boolean) = showSeconds != showMs',
    ],
    [
      'a backticked keyword call',
      'fun joined(timeoutMs: Long) = Mono.`when`(mirrors.map { fetch(it) }).timeout(timeoutMs)',
    ],
    ['a keyword selector', 'fun next(ttlMs: Long) = flow.`in`(ttlMs) + `object`(ttlMs)'],
    ['unit text in a string', 'val hint = "timeoutMs = ttlSeconds"'],
    ['a named constant factor', 'fun ms(ttlSeconds: Long) = ttlSeconds * MILLIS_PER_SECOND'],
    ['division by a whole second', 'val nowSeconds = System.currentTimeMillis() / 1000'],
    ['division of a millisecond name', 'val elapsedSecs = elapsedMs / 1000.0'],
    ['a second name times a thousand', 'val timeoutMs = timeoutSecs * 1000'],
    ['a thousand times a second name', 'val timeoutMs = 1000 * timeoutSecs'],
    [
      'a factor computed from two constants',
      'fun at(ttlSeconds: Long) = System.currentTimeMillis() + ttlSeconds * (10 * 100)',
    ],
    ['a time unit call without arguments', 'val name = TimeUnit.SECONDS.lowercase()'],
    [
      'a time unit call with a named argument',
      'val x = TimeUnit.SECONDS.sleep(duration = timeoutMs)',
    ],
    ['an exact narrowing of a count', 'val total = Math.toIntExact(count)'],
    ['a remainder of seconds', 'val timeoutMs = ttlSeconds % 60'],
    ['an element of a named list', 'val timeoutMs = ttlSeconds[0]'],
    ['a negative pause', 'fun stop() { Thread.sleep(-1) }'],
    ['a declaration with no value yet', 'val timeoutMs ='],
    ['a non-null assertion on a named value', 'val timeoutMs = timeoutMillis!!'],
    ['a thousand times a count', 'val timeoutMs = 1000 * attempts'],
    ['a dot with no member name', 'val x = items.(timeoutMs)'],
    ['a cast with no type before a closing bracket', 'val x = outer(a as) + inner(b)'],
    [
      'chained on a new line',
      'fun ms(ttlSeconds: Long) = Duration\n        .ofSeconds(ttlSeconds)\n        .toMillis()',
    ],
  ])('passes %s', (_name, line) => {
    expect(found([line])).toEqual([]);
  });

  it('flags a toDuration call that names another unit', () => {
    expect(found(['val wait = timeoutMs.toDuration(DurationUnit.SECONDS)'])).toEqual([1]);
  });

  it('still checks calls beside a fun interface that declares no function', () => {
    expect(
      found([
        'fun pause(pauseSeconds: Long) { Thread.sleep(pauseSeconds) }',
        'fun interface Marker',
      ]),
    ).toEqual([1]);
  });

  it('reports nothing for an assignment that the file ends on', () => {
    expect(messages(['val timeoutMs ='])).toEqual([]);
  });

  it('checks an argument of a call that is never closed', () => {
    const source = 'fun pause(pauseSeconds: Long) { Thread.sleep(pauseSeconds;';
    expect(timeUnitMismatches(scanKotlinSource(source)).map(({ offset }) => offset)).toEqual([
      source.lastIndexOf('pauseSeconds'),
    ]);
  });

  it('shortens a long operand in the message', () => {
    expect(
      messages([
        'fun at(realm: Realm) = System.currentTimeMillis() + realm.configuration.maximumSessionLifetimeSeconds',
      ]),
    ).toEqual([
      '`System.currentTimeMillis()` is in milliseconds and `realm.configuration.maximumSessionLif...` is in seconds, so the result is off by 1000x. Bring both sides to one unit first: convert the value once where it enters (`realm.configuration.maximumSessionLif... * 1000`), and name the result with its unit.',
    ]);
  });

  it('cuts a long name before an emoji, not inside it', () => {
    const name = 'n'.repeat(35);
    const source = `val timeoutMs: Long = \`${name}\u{1F600}s\`.timeoutSeconds`;

    expect(messages([source])).toEqual([
      `\`timeoutMs\` is named in milliseconds but gets \`\`${name}...\`, which is in seconds (off by 1000x). Convert the value once where it enters (\`\`${name}... * 1000\`); or, if the name is wrong, rename it to its real unit.`,
    ]);
  });

  it('checks kotlin.time units only where the extension is imported', () => {
    const line = 'fun ttl(ttlMs: Long) = ttlMs.seconds';
    expect(found([line], ['import kotlin.time.Duration.Companion.seconds'])).toEqual([1]);
    expect(found([line])).toEqual([]);
    expect(
      found(
        ['fun ttl(ttlMs: Long) = ttlMs.milliseconds'],
        ['import kotlin.time.Duration.Companion.*'],
      ),
    ).toEqual([]);
  });

  it('flags epoch times cut to an Int and leaves durations alone', () => {
    expect(found(['val stamp = (System.currentTimeMillis() / 1000).toInt()'])).toEqual([1]);
    expect(found(['val stamp = Math.toIntExact(Instant.now().epochSecond)'])).toEqual([1]);
    expect(found(['val stamp = Date().time.toInt()'])).toEqual([1]);
    expect(found(['fun late(ttlSeconds: Long) = Date().getTime() > ttlSeconds'])).toEqual([1]);
    expect(
      found(['fun elapsed(startedMs: Long) = (System.currentTimeMillis() - startedMs).toInt()']),
    ).toEqual([]);
  });

  it('names both units, the factor and the conversion', () => {
    expect(
      messages(['fun deadline(ttlSeconds: Long) = System.currentTimeMillis() + ttlSeconds']),
    ).toEqual([
      '`System.currentTimeMillis()` is in milliseconds and `ttlSeconds` is in seconds, so the result is off by 1000x. Bring both sides to one unit first: convert the value once where it enters (`ttlSeconds * 1000`), and name the result with its unit.',
    ]);
  });

  it('scans deeply nested and generated expressions without running out of stack', () => {
    const depth = 5000;
    const nested = `${'f('.repeat(depth)}timeoutMs${')'.repeat(depth)}`;
    expect(found([`fun deep(timeoutMs: Long) = ${nested}`])).toEqual([]);
    expect(
      found([`fun deep(timeoutMs: Long) = ${'('.repeat(depth)}1${')'.repeat(depth)}`]),
    ).toEqual([]);
  });

  it('keeps the F digits of hexadecimal literals', () => {
    const values = kotlinTokens('0x1F 0xFFL 0x0fu 1.5f 10L 1_000F')
      .filter(({ kind }) => kind === 'num')
      .map(({ value }) => value);
    expect(values).toEqual([31, 255, 15, expect.closeTo(1.5), 10, 1000]);
  });

  it('gives no value to a number too large to hold', () => {
    expect(kotlinTokens('1e999').map(({ value }) => value)).toEqual([undefined]);
  });
});

describe('timeUnitMismatches through other expression forms', () => {
  it.each([
    ['a negated comparison', 'val stale = !(timeoutMs > ttlSeconds)'],
    ['a cast', 'val timeoutMs = ttlSeconds as Long'],
    ['a safe cast', 'val timeoutMs = ttlSeconds as? Long'],
    ['a widening conversion', 'val timeoutMs = ttlSeconds.toLong()'],
    [
      'a named argument after an elvis',
      'val x = connect(cached ?: load(), timeoutMs = ttlSeconds)',
    ],
    [
      'a positional argument of a function of the file',
      'fun pause(timeoutMs: Long) = Unit; fun run(ttlSeconds: Long) = pause(ttlSeconds)',
    ],
    ['a call with only a trailing lambda', 'val timeoutSecs = measureNanoTime { work() }'],
  ])('flags %s', (_name, line) => {
    expect(found([line])).toEqual([1]);
  });
});

describe('timeUnitMismatches on names every JavaScript object has', () => {
  it.each([
    ['toString() scaled by a constant', 'val d = 1000 * x.toString()'],
    ['toString() compared with a duration', 'fun same(ttlMs: Long) = x.toString() == ttlMs'],
    ['constructor() scaled by a constant', 'val e = constructor(x) * 1000'],
    ['a duration passed to constructor()', 'val e = constructor(ttlMs)'],
    ['a member valueOf() scaled by a constant', 'val e = 1000 * Money.valueOf(x)'],
    ['a constructor property of a duration', 'val e = ttlMs.constructor'],
  ])('passes %s', (_name, line) => {
    expect(found([line], ['import kotlin.time.Duration.Companion.*'])).toEqual([]);
  });

  it('still reports a real mismatch beside them', () => {
    expect(found(['val d = 1000 * x.toString()', 'val timeoutMs = config.timeoutSeconds'])).toEqual(
      [2],
    );
  });
});
