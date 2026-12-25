import { describe, expect, it } from 'vitest';
import { type Check, type Ruled } from '../typed/typed-scan.mts';
import { foundRuleLines as found } from '../typed/test-support/scan-found.mts';
import { logAndRethrow as untypedLogAndRethrow } from './log-and-rethrow.mts';

const logAndRethrow: Check<Ruled> = untypedLogAndRethrow;

function guarded(handler: string[], { name = 'e' } = {}) {
  const body = handler.map((line: string) => `        ${line}`).join('\n');
  return `fun load(): String {\n    try {\n        return read()\n    } catch (${name}: IOException) {\n${body}\n    }\n}\n`;
}

describe('logAndRethrow', () => {
  it.each<[string, string[], { name: string }?]>([
    ['the exception logged and rethrown', ['log.error("load failed", e)', 'throw e']],
    [
      'a warn log and a wrapping throw',
      ['log.warn("load failed", e)', 'throw LoadException("x", e)'],
    ],
    ['a member in the log', ['log.error("failed: {}", e.message)', 'throw e']],
    ['a template in the log', ['log.error("failed: $e")', 'throw e']],
    ['an expression template in the log', [`log.error("failed: \${e.message}")`, 'throw e']],
    ['a kotlin-logging lambda', ['logger.error(e) { "failed" }', 'throw LoadException(e)']],
    ['a named cause', ['log.error("failed", e)', 'throw LoadException("x", cause = e)']],
    ['a cast in the log', ['log.error("failed", e as Throwable)', 'throw e']],
    ['a JUL severe level', ['log.log(Level.SEVERE, "failed", e)', 'throw e']],
    ['statements between', ['log.error("failed", e)', 'cleanup()', 'throw e']],
  ])('flags %s', (_name, handler, options) => {
    expect(found(logAndRethrow, guarded(handler, options))).toEqual([['LogAndRethrow', 5]]);
  });

  it.each<[string, string[], { name: string }?]>([
    ['a debug log', ['log.debug("failed", e)', 'throw e']],
    ['an info log', ['log.info("failed", e)', 'throw e']],
    ['a log without the exception', ['log.error("failed")', 'throw LoadException("x", e)']],
    ['a log that only mentions a longer name', ['log.error("failed", err)', 'throw e']],
    ['a throw without the cause', ['log.error("failed", e)', 'throw LoadException("x")']],
    ['a throw of the message only', ['log.error("failed", e)', 'throw LoadException(e.message)']],
    ['a log and a return', ['log.error("failed", e)', 'return ""']],
    ['a throw that comes before the log', ['throw e', 'log.error("failed", e)']],
    ['a throw under a condition', ['log.error("failed", e)', 'if (strict) throw e']],
    ['a throw in a block', ['log.error("failed", e)', 'if (strict) {', '    throw e', '}']],
    ['a log under a condition', ['if (verbose) {', '    log.error("failed", e)', '}', 'throw e']],
    ['a throw in a lambda', ['log.error("failed", e)', 'run { throw e }']],
    ['an ignored name', ['log.error("failed")', 'throw e'], { name: '_' }],
    ['a receiver that is not a logger', ['console.error("failed", e)', 'throw e']],
  ])('passes %s', (_name, handler, options) => {
    expect(found(logAndRethrow, guarded(handler, options))).toEqual([]);
  });

  it('reports the nested catch that logs and rethrows, not the outer one', () => {
    const source =
      'fun load() {\n    try {\n        try {\n            read()\n        } catch (inner: IOException) {\n            log.error("inner", inner)\n            throw inner\n        }\n    } catch (outer: IOException) {\n        log.error("outer", inner)\n        throw outer\n    }\n}\n';

    expect(found(logAndRethrow, source)).toEqual([['LogAndRethrow', 6]]);
  });
});
