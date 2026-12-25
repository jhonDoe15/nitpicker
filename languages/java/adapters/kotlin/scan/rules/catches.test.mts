import { describe, expect, it } from 'vitest';
import { type Check, type Ruled, type Subjected, scanKotlinSource } from '../typed/typed-scan.mts';
import { foundRuleLines as found } from '../typed/test-support/scan-found.mts';
import {
  booleanFlags as untypedBooleanFlags,
  catchOnlyLogs as untypedCatchOnlyLogs,
  swallowedCatchBlocks as untypedSwallowedCatchBlocks,
} from './catches.mts';

const booleanFlags: Check<Subjected> = untypedBooleanFlags;
const catchOnlyLogs: Check<Ruled> = untypedCatchOnlyLogs;
const swallowedCatchBlocks: (code: string) => Set<number> = untypedSwallowedCatchBlocks;

function guarded(handler: string[], { type = 'IOException', name = 'e' } = {}) {
  return `fun load(): String? {\n    try {\n        return read()\n    } catch (${name}: ${type}) {\n${handler.map((line: string) => `        ${line}`).join('\n')}\n    }\n    return null\n}\n`;
}

describe('catchOnlyLogs', () => {
  it.each<[string, string[], { name: string }?]>([
    ['a log call without the exception', ['log.error("load failed")']],
    ['a log call with the exception', ['log.error("load failed", e)']],
    ['a log and a default', ['logger.warn("load failed: {}", e.message)', 'return ""']],
    ['a default alone', ['return null']],
    ['an empty-list default', ['return emptyList<String>().toString()']],
    ['a cleanup call on another object', ['future.cancel(true)', 'return null']],
    [
      'a log helper and a default helper',
      ['logFailure("x")', 'this.reportError()', 'return useDefault()'],
    ],
    ['a stack trace print', ['e.printStackTrace()']],
    ['an ignored exception named _', ['log.info("skipped")'], { name: '_' }],
  ])('flags a catch with %s', (_name, handler, options) => {
    expect(found(catchOnlyLogs, guarded(handler, options))).toEqual([
      ['CatchOnlyLogsOrReturnsDefault', 4],
    ]);
  });

  it.each<[string, string[], { type: string }?]>([
    ['a rethrow with the cause', ['throw LoadException("load failed", e)']],
    ['a rethrow after logging', ['log.error("load failed", e)', 'throw e']],
    ['a failure result', ['return Result.failure(e).toString()']],
    ['the exception passed on', ['failures.add(e)']],
    ['an error response', ['return ResponseEntity.status(500).build<String>().toString()']],
    ['an empty catch, which detekt reports', []],
    ['a failing call that returns Nothing', [`error("load failed: \${e.message}")`]],
    ['a TODO', ['TODO()']],
    ['an assertion failure', ['fail("load failed")']],
    ['a cancellation check', ['currentCoroutineContext().ensureActive()']],
    ['a fallback lookup', ['return fallbackLookup()']],
    ['a fallback on another object', ['return cache.loadFrom(backup)']],
    ['a cleanup call and an exit', ['log.error("failed", e)', 'cleanup()', 'Exit.exit(1)']],
    ['a halt', ['Runtime.getRuntime().halt(1)']],
    [
      'an interrupt, which SwallowedInterrupt reads',
      ['log.warn("stop")'],
      { type: 'InterruptedException' },
    ],
    ['a qualified interrupt type', ['return null'], { type: 'java.lang.InterruptedException' }],
  ])('passes a catch with %s', (_name, handler, options) => {
    expect(found(catchOnlyLogs, guarded(handler, options))).toEqual([]);
  });

  const probed = (tried: string, answer: string, type = 'ClassCastException') =>
    `fun holds(element: Any?): Any? {\n    return try {\n        ${tried}\n    } catch (e: ${type}) {\n        ${answer}\n    }\n}\n`;

  it.each([
    ['super.contains(element)', 'false'],
    ['backing.keys.contains(element as K)', 'false'],
    ['backing[element]', 'null'],
    ['items.indexOf(element)', '-1'],
    ['backing[element as K]', 'null'],
  ])('passes a collection probe %s that answers for a wrong type', (tried, answer) => {
    expect(found(catchOnlyLogs, probed(tried, answer))).toEqual([]);
  });

  it.each([
    ['store.load(element)', 'false', 'ClassCastException'],
    ['backing.get(element) as String', 'null', 'ClassCastException'],
    ['check(backing.get(element))', 'false', 'ClassCastException'],
    ['backing.contains(element)', 'true', 'ClassCastException'],
    ['backing.contains(element)', 'false', 'RuntimeException'],
    ['future.get()', 'null', 'ClassCastException'],
    ['loadAll().contains(element)', 'false', 'ClassCastException'],
    ['backing.contains(element)', 'false', 'NullPointerException'],
  ])('flags %s answering %s for %s', (tried, answer, type) => {
    expect(found(catchOnlyLogs, probed(tried, answer, type))).toEqual([
      ['CatchOnlyLogsOrReturnsDefault', 4],
    ]);
  });

  const clause = (type: string, answer: string) => `catch (e: ${type}) {\n        ${answer}\n    }`;
  const twice = (first: string, second: string) =>
    `fun holds(element: Any?): Boolean {\n    try {\n        return backing.contains(element)\n    } ${first} ${second}\n}\n`;

  it('passes a null check caught beside the wrong type', () => {
    const wrong = clause('ClassCastException', 'return false');
    const none = clause('NullPointerException', 'return false');

    expect(found(catchOnlyLogs, twice(wrong, none))).toEqual([]);
    expect(found(catchOnlyLogs, twice(none, wrong))).toEqual([]);
  });

  it('flags a null check whose wrong type is caught by another try', () => {
    const attempt = (type: string) =>
      `    try {\n        return backing.contains(element)\n    } ${clause(type, 'return false')}\n    prepare()\n`;
    const text = `fun holds(element: Any?): Boolean {\n${attempt('NullPointerException')}${attempt('ClassCastException')}}\n`;

    expect(found(catchOnlyLogs, text)).toEqual([['CatchOnlyLogsOrReturnsDefault', 4]]);
  });

  it('passes a log before a throw, and flags one the code goes on after', () => {
    const logged = (next: string) =>
      `fun load() {\n    try {\n        read()\n    } catch (e: IOException) {\n        log.warn("failed", e)\n    }\n    ${next}\n}\n`;

    expect(found(catchOnlyLogs, logged('throw IllegalStateException("not read")'))).toEqual([]);
    expect(found(catchOnlyLogs, logged('write()'))).toHaveLength(1);
  });

  it('passes the catch of a retry loop', () => {
    const source =
      'fun load(): String {\n    repeat(3) {\n        try {\n            return read()\n        } catch (e: IOException) {\n            log.warn("retrying")\n        }\n    }\n    throw IllegalStateException("gave up")\n}\n';

    expect(found(catchOnlyLogs, source)).toEqual([]);
  });

  it('reads the catch parameter only in code, not in a log message or a comment', () => {
    const source = guarded(['log.error("e is broken: $e")', '// e', 'return null']);

    expect(found(catchOnlyLogs, source)).toEqual([['CatchOnlyLogsOrReturnsDefault', 4]]);
  });
});

describe('swallowedCatchBlocks', () => {
  it('holds every catch of InterruptedException, so its log calls are not reported a second time', () => {
    const source = guarded(['Thread.currentThread().interrupt()', 'log.warn("stop")'], {
      type: 'InterruptedException',
    });

    expect(swallowedCatchBlocks(scanKotlinSource(source).code)).toEqual(
      new Set([source.indexOf('{', source.indexOf('catch'))]),
    );
  });
});

describe('booleanFlags', () => {
  it.each([
    [
      'an if on the flag',
      'fun render(text: String, bold: Boolean): String {\n    if (bold) return "<b>$text</b>"\n    return text\n}\n',
    ],
    [
      'a negated flag in an expression body',
      'fun render(text: String, bold: Boolean) = if (!bold) text else "<b>$text</b>"\n',
    ],
    [
      'a when on the flag',
      'fun render(text: String, bold: Boolean): String = when (bold) {\n    true -> "<b>$text</b>"\n    else -> text\n}\n',
    ],
    [
      'a flag in a combined condition',
      'fun send(text: String, urgent: Boolean): String {\n    if (urgent && text.isNotEmpty()) return "!"\n    return text\n}\n',
    ],
    [
      'a member of a public class',
      'class Renderer(private val tag: String) {\n    fun render(text: String, bold: Boolean): String {\n        if (bold) return text\n        return tag\n    }\n}\n',
    ],
    [
      'a member of a public class inside a public object',
      'object Holder {\n    class Renderer {\n        fun render(bold: Boolean): String {\n            if (bold) return "b"\n            return ""\n        }\n    }\n}\n',
    ],
    [
      'a flag behind package and import lines holding "internal"',
      'package com.acme.internal\n\nimport com.acme.internal.Api\n\nclass Renderer {\n    fun render(bold: Boolean): String {\n        if (bold) return "b"\n        return ""\n    }\n}\n',
    ],
    [
      'a public class after a private constant and a private function',
      'private const val TAG = "x"\n\nprivate fun helper() = 1\n\nclass Renderer {\n    fun render(bold: Boolean): String {\n        if (bold) return "b"\n        return ""\n    }\n}\n',
    ],
    [
      'a public class after an annotation line',
      '@Service\nclass Renderer {\n    fun render(bold: Boolean): String {\n        if (bold) return "b"\n        return ""\n    }\n}\n',
    ],
    [
      'a public function after a private function that returns an object',
      'private fun x() = object {\n    val a = 1\n}\n\nfun render(bold: Boolean): String {\n    if (bold) return "b"\n    return ""\n}\n',
    ],
    [
      'a companion object of a public class',
      'class Renderer {\n    companion object {\n        fun render(bold: Boolean): String {\n            if (bold) return "b"\n            return ""\n        }\n    }\n}\n',
    ],
    [
      'a subject-less when',
      'fun render(bold: Boolean): String = when {\n    bold -> "b"\n    else -> ""\n}\n',
    ],
    [
      'a while on the flag',
      'fun poll(running: Boolean) {\n    while (running) {\n        tick()\n    }\n}\n',
    ],
    [
      'a comparison with a boolean literal',
      'fun render(bold: Boolean): String {\n    if (bold == true) return "b"\n    return ""\n}\n',
    ],
    [
      'a use inside a nested lambda',
      'fun render(items: List<String>, bold: Boolean): List<String> {\n    return items.map { if (bold) it.uppercase() else it }\n}\n',
    ],
  ])('flags %s', (_name, source) => {
    expect(found(booleanFlags, source).map(([rule]) => rule)).toEqual(['BooleanFlagParameter']);
  });

  it.each([
    [
      'a nullable Boolean, which is a tri-state rather than a flag',
      'fun render(text: String, bold: Boolean?): String = when (bold) {\n    true -> "<b>$text</b>"\n    else -> text\n}\n',
    ],
    [
      'a private function',
      'private fun render(text: String, bold: Boolean): String {\n    if (bold) return text\n    return text\n}\n',
    ],
    [
      'an override',
      'override fun render(text: String, bold: Boolean): String {\n    if (bold) return text\n    return text\n}\n',
    ],
    ['a setter', 'fun setEnabled(enabled: Boolean) {\n    if (enabled) start()\n}\n'],
    [
      'a builder',
      'fun withCache(cache: Boolean): Builder {\n    if (cache) start()\n    return this\n}\n',
    ],
    [
      'an annotated parameter',
      'fun render(@RequestParam bold: Boolean): String {\n    if (bold) return "b"\n    return ""\n}\n',
    ],
    [
      'a nullable flag, left to TriStateBoolean',
      'fun render(text: String, bold: Boolean?): String = when (bold) {\n    true -> "<b>$text</b>"\n    else -> text\n}\n',
    ],
    [
      'a flag passed on, not branched on',
      'fun render(text: String, bold: Boolean): Span = Span(text, bold)\n',
    ],
    [
      'a function of an internal class',
      'internal class Renderer {\n    fun render(text: String, bold: Boolean): String {\n        if (bold) return text\n        return text\n    }\n}\n',
    ],
    [
      'a function of a private class',
      'private class Renderer(val tag: String) {\n    fun render(text: String, bold: Boolean): String {\n        if (bold) return text\n        return text\n    }\n}\n',
    ],
    [
      'a function of a class inside a private object',
      'private object Holder {\n    class Renderer {\n        fun render(bold: Boolean): String {\n            if (bold) return "b"\n            return ""\n        }\n    }\n}\n',
    ],
    [
      'a local function',
      'fun outer(text: String): String {\n    fun inner(bold: Boolean): String {\n        if (bold) return text\n        return text\n    }\n    return inner(true)\n}\n',
    ],
    [
      'a flag compared, not used as the condition',
      'fun same(a: Boolean, b: Boolean): Int {\n    if (a == b) return 1\n    return 0\n}\n',
    ],
    [
      'a function of an anonymous object',
      'fun make() = object {\n    fun render(bold: Boolean): String {\n        if (bold) return "b"\n        return ""\n    }\n}\n',
    ],
    [
      'a function of a private object after a public class',
      'class Api\n\nprivate object Holder {\n    fun render(bold: Boolean): String {\n        if (bold) return "b"\n        return ""\n    }\n}\n',
    ],
    [
      'a loop variable that shadows the flag',
      'fun render(bold: Boolean, items: List<Boolean>) {\n    for (bold in items) {\n        if (bold) tick()\n    }\n}\n',
    ],
    [
      'a lambda parameter that shadows the flag',
      'fun render(bold: Boolean, items: List<Boolean>) = items.filter { bold -> if (bold) true else false }\n',
    ],
    [
      'a local value that shadows the flag',
      'fun render(bold: Boolean): String {\n    val bold = compute()\n    if (bold) return "b"\n    return ""\n}\n',
    ],
  ])('passes %s', (_name, source) => {
    expect(found(booleanFlags, source)).toEqual([]);
  });
});

describe('text that only looks like a handler or a flag', () => {
  it.each([
    'fun f() {\n    log()\n    catch (e: Exception) { log("x") }\n}\n',
    'fun f() {\n    run { work() } catch (e: Exception) { log("x") }\n}\n',
  ])('reports the logging catch with no try before it in %j', (source) => {
    expect(found(catchOnlyLogs, source).map(([rule]) => rule)).toEqual([
      'CatchOnlyLogsOrReturnsDefault',
    ]);
  });

  it('finds no flag in a function without a body', () => {
    const source = 'interface Loads {\n    fun load(fast: Boolean)\n}\n';

    expect(found(booleanFlags, source)).toEqual([]);
  });
});
