import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  LOG_LEVELS,
  LOGGER_NAME_PATTERNS,
  isFailureCall,
  logCalls,
  loggerNames,
  topLevelArguments,
} from './loggers.mts';

const GRADLE = path.resolve(import.meta.dirname, '../gradle');
const HANDLING = readFileSync(path.join(GRADLE, 'kotlin-psi/catches/Handling.java'), 'utf8');
const RULESET = readFileSync(path.join(GRADLE, 'pmd-ruleset.xml'), 'utf8');
const SWALLOWED_INTERRUPT = RULESET.slice(
  RULESET.indexOf('<rule name="SwallowedInterrupt"'),
  RULESET.indexOf('</rule>', RULESET.indexOf('<rule name="SwallowedInterrupt"')),
);

function quoted(text: string, quote: string): string[] {
  return [...text.matchAll(new RegExp(`${quote}([^${quote}]*)${quote}`, 'gu'))].map(
    ([, value]) => value ?? '',
  );
}

function between(text: string, start: string, end: string): string {
  const from = text.indexOf(start) + start.length;
  return text.slice(from, text.indexOf(end, from));
}

function printed(pattern: RegExp): string {
  return `${pattern.source}${pattern.flags.includes('i') ? ' (i)' : ''}`;
}

describe('loggerNames', () => {
  it.each([
    ['SLF4J', 'private val log = LoggerFactory.getLogger(Foo::class.java)', ['log']],
    ['kotlin-logging', 'private val audit = KotlinLogging.logger {}', ['audit']],
    ['Log4j2', 'val out: Logger = LogManager.getLogger()', ['out']],
    ['JUL', 'val journal = java.util.logging.Logger.getLogger(Foo::class.java.name)', ['journal']],
    [
      'Java SLF4J',
      'private static final Logger journal = LoggerFactory.getLogger(Foo.class);',
      ['journal'],
    ],
    ['no logger', 'val value = compute(3)', []],
  ])('finds the %s declaration', (_library, code, names) => {
    expect([...loggerNames(code)]).toEqual(names);
  });
});

describe('logCalls', () => {
  it('finds calls on declared loggers and on names ending in log or logger', () => {
    const code = [
      'val journal = LoggerFactory.getLogger(Foo::class.java)',
      'journal.warn("slow", e)',
      'LOGGER.info("done")',
      'logger.error(e) { "failed" }',
      'logger?.warn("maybe")',
      'logger.atError { cause = e }',
      'Log.e(TAG, "android", e)',
      'auditLog.debug("x")',
      'service.error("not a logger", e)',
      'journal.size()',
    ].join('\n');

    expect(logCalls(code).map(({ receiver, level, args }) => ({ receiver, level, args }))).toEqual([
      { receiver: 'journal', level: 'warn', args: ['"slow"', 'e'] },
      { receiver: 'LOGGER', level: 'info', args: ['"done"'] },
      { receiver: 'logger', level: 'error', args: ['e'] },
      { receiver: 'logger', level: 'warn', args: ['"maybe"'] },
      { receiver: 'logger', level: 'atError', args: [] },
      { receiver: 'Log', level: 'e', args: ['TAG', '"android"', 'e'] },
      { receiver: 'auditLog', level: 'debug', args: ['"x"'] },
    ]);
  });

  it('accepts log, logger and names ending at a camelCase or underscore boundary only', () => {
    const code = [
      'dialog.error("x", e)',
      'catalog.warn("x", e)',
      'backlog.error("x", e)',
      'changelog.error("x", e)',
      'log.error("a")',
      'Logger.warn("b")',
      'LOG.error("c")',
      'appLogger.error("d")',
      'AUDIT_LOG.error("e")',
      'audit_log.warn("f")',
      'audit_logger.warn("g")',
    ].join('\n');

    expect(logCalls(code).map(({ receiver }) => receiver)).toEqual([
      'log',
      'Logger',
      'LOG',
      'appLogger',
      'AUDIT_LOG',
      'audit_log',
      'audit_logger',
    ]);
  });

  it('keeps the trailing lambda and the fluent chain in the text of the call', () => {
    const [lambda] = logCalls('logger.error(e) { "failed ${x}" }\nrun()');
    const [chain] = logCalls(
      'logger.atError().setCause(e).addKeyValue("a", f(b)).log("x");\nrun();',
    );

    expect(lambda?.text).toBe('logger.error(e) { "failed ${x}" }');
    expect(chain?.text).toBe('logger.atError().setCause(e).addKeyValue("a", f(b)).log("x")');
  });
});

describe('isFailureCall', () => {
  it.each([
    ['logger.warn("x")', true],
    ['logger.error("x")', true],
    ['logger.warning("x")', true],
    ['logger.severe("x")', true],
    ['logger.atWarn { }', true],
    ['Log.w(TAG, "x")', true],
    ['Log.e(TAG, "x")', true],
    ['logger.log(Level.SEVERE, "x")', true],
    ['logger.log(Level.WARNING, "x")', true],
    ['logger.log(Level.INFO, "x")', false],
    ['logger.debug("x")', false],
    ['logger.info("x")', false],
    ['logger.trace("x")', false],
    ['logger.fine("x")', false],
    ['Log.d(TAG, "x")', false],
  ])('%s is %s', (code, expected) => {
    expect(logCalls(code).map(isFailureCall)[0]).toBe(expected);
  });
});

describe('topLevelArguments', () => {
  it('splits on commas outside brackets and trims', () => {
    expect(topLevelArguments(' "a", f(b, c), listOf(d, e) , {x, y}')).toEqual([
      '"a"',
      'f(b, c)',
      'listOf(d, e)',
      '{x, y}',
    ]);
  });
});

describe('one notion of a log call for the handler rules', () => {
  it('gives the Kotlin program and the Java SwallowedInterrupt rule the levels and logger names of loggers.mjs', () => {
    const javaLevels = quoted(between(HANDLING, 'LOG_LEVELS =', ');'), '"');
    const javaNames = [
      ...between(HANDLING, 'LOGGER_NAMES =', 'CONSOLE =').matchAll(
        /Pattern\.compile\("([^"]+)"(, Pattern\.CASE_INSENSITIVE)?\)/gu,
      ),
    ].map(([, source, flag]) => `${source ?? ''}${flag === undefined ? '' : ' (i)'}`);
    const xpathLevels = quoted(between(SWALLOWED_INTERRUPT, '$levels := (', ')'), "'");
    const xpathNames = [
      ...SWALLOWED_INTERRUPT.matchAll(/matches\(@Name, '([^']+)'(, 'i')?\)/gu),
    ].map(([, source, flag]) => `${source ?? ''}${flag === undefined ? '' : ' (i)'}`);

    expect(javaLevels).toEqual(LOG_LEVELS);
    expect(xpathLevels).toEqual(LOG_LEVELS);
    expect(javaNames).toEqual(LOGGER_NAME_PATTERNS.map(printed));
    expect(xpathNames).toEqual(LOGGER_NAME_PATTERNS.map(printed));
  });

  it('gives both the same console and stack trace calls', () => {
    const javaConsole = quoted(between(HANDLING, 'CONSOLE = Set.of(', ');'), '"');
    const xpathConsole = quoted(between(SWALLOWED_INTERRUPT, "[@MethodName = ('print'", ')]'), "'");

    expect(javaConsole).toEqual(['print', 'println', 'printf', 'format']);
    expect(['print', ...xpathConsole]).toEqual(javaConsole);
    expect(/STACK_TRACE = "(\w+)"/u.exec(HANDLING)?.[1]).toBe('printStackTrace');
    expect(/\$call\/@MethodName = '(\w+)'/u.exec(SWALLOWED_INTERRUPT)?.[1]).toBe('printStackTrace');
  });
});

describe('a log call the source does not finish', () => {
  it.each([
    ['an argument list that is never closed', 'log.error("boom"'],
    ['a lambda block that is never closed', 'log.error {'],
  ])('is not reported for %s', (_case, code) => {
    expect(logCalls(code)).toEqual([]);
  });

  it('ends the text at the arguments when the lambda after them is never closed', () => {
    const [call] = logCalls('log.atError("x") { message =');

    expect(call).toEqual({
      index: 0,
      receiver: 'log',
      level: 'atError',
      open: 11,
      close: 15,
      args: ['"x"'],
      text: 'log.atError("x")',
    });
  });

  it('does not treat a level-less `log` block as a failure', () => {
    const [call] = logCalls('logger.log { "started" }');

    expect(call).toEqual({
      index: 0,
      receiver: 'logger',
      level: 'log',
      open: 11,
      close: 23,
      lambda: { open: 11, close: 23 },
      args: [],
      text: 'logger.log { "started" }',
    });
    expect(isFailureCall({ level: 'log', args: [] })).toBe(false);
  });
});
