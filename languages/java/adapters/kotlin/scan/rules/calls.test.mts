import { describe, expect, it } from 'vitest';
import { type Check, type Ruled, type Subjected } from '../typed/typed-scan.mts';
import { foundRuleLines as found } from '../typed/test-support/scan-found.mts';
import {
  logTemplates as untypedLogTemplates,
  shellCommands as untypedShellCommands,
  standardStreams as untypedStandardStreams,
} from './calls.mts';

const logTemplates: Check<Ruled> = untypedLogTemplates;
const shellCommands: Check<Subjected> = untypedShellCommands;
const standardStreams: Check<Ruled> = untypedStandardStreams;

function body(lines: string[]) {
  return `fun f(user: String, repo: Repo, items: List<String>) {\n${lines.map((line: string) => `    ${line}`).join('\n')}\n}\n`;
}

describe('logTemplates', () => {
  it.each([
    ['a string template', 'log.info("user $user")'],
    ['a template expression', `logger.info("user \${user.trim()}")`],
    ['a warn level', 'log.warn("user $user")'],
    ['a JUL config level', 'log.config("user $user")'],
    ['a constant next to a runtime value', 'log.info("$APP user " + user)'],
    ['a concatenation', 'LOGGER.warn("user " + user)'],
    ['a format call', 'log.error(String.format("user %s", user))'],
    ['a format extension', 'log.info("user %s".format(user))'],
    ['a companion logger', 'this.orderLogger.info("user $user")'],
    ['a java.util.logging level', 'log.severe("user $user")'],
    ['a level argument', 'log.log(Level.INFO, "user $user")'],
  ])('flags %s in the message of a log call', (_name, line) => {
    expect(found(logTemplates, body([line]))).toEqual([['LogStringConcatenation', 2]]);
  });

  it.each([
    ['placeholders', 'log.info("user {}", user)'],
    ['a lambda message', 'logger.info { "user $user" }'],
    ['a plain literal', 'log.info("started")'],
    ['an escaped dollar', 'log.info("costs \\$5")'],
    ['a template outside the message', 'log.info("user {}", "<$user>")'],
    ['a call on something that is not a logger', 'catalog.info("user $user")'],
    ['a print, which detekt reports', 'println("user $user")'],
    ['a template in a comment', '// log.info("user $user")'],
    ['a debug level, which GuardLogStatement covers in Java', 'log.debug("cache miss for $user")'],
    ['a trace level', 'log.trace("user $user")'],
    ['an Android level', 'Log.d(TAG, "user $user")'],
  ])('passes %s', (_name, line) => {
    expect(found(logTemplates, body([line]))).toEqual([]);
  });

  it.each([
    ['a concatenated const val', 'log.info("Starting " + APP)'],
    ['a const val in a template', 'log.info("Starting $APP")'],
    ['a lowercase const val in a template', `log.info("Starting \${name}")`],
    ['a const val of an object', `log.info("Starting \${Names.app}")`],
    ['an object constant', 'log.info("Starting " + Names.APP + " " + 2)'],
  ])('passes %s, a compile-time constant', (_name, line) => {
    const source = `object Names { const val app = "a" }\nprivate const val APP = "orders"\nprivate const val name = "orders"\n${body([line])}`;

    expect(found(logTemplates, source)).toEqual([]);
  });
});

describe('shellCommands', () => {
  it.each([
    ['sh -c', 'ProcessBuilder("sh", "-c", "ls $user").start()'],
    ['bash -c through a list', 'ProcessBuilder(listOf("/bin/bash", "-c", user)).start()'],
    ['cmd /c', 'ProcessBuilder("cmd.exe", "/c", "dir").start()'],
    ['powershell -Command', 'ProcessBuilder("powershell", "-Command", user).start()'],
  ])('flags a shell run with %s', (_name, line) => {
    expect(found(shellCommands, body([line]))).toEqual([['ShellCommand', 2]]);
  });

  it.each([
    ['an argument list', 'ProcessBuilder("git", "log", user).start()'],
    ['a shell running a script file', 'ProcessBuilder("sh", "build.sh").start()'],
    ['a flag that is not -c', 'ProcessBuilder("bash", "--version").start()'],
  ])('passes %s', (_name, line) => {
    expect(found(shellCommands, body([line]))).toEqual([]);
  });
});

describe('standardStreams', () => {
  it.each([
    ['System.out', 'System.out.append(text)'],
    ['System.err', 'System.err.println(text)'],
    ['a qualified System.out', 'java.lang.System.out.append(text)'],
    ['a stream passed on', 'show(System.out)'],
    ['a method reference', 'items.forEach(System.out::println)'],
    ['a string template', `val text = "\${System.out}"`],
    ['a safe call', 'System?.out?.append(text)'],
    ['a backticked name', '`System`.out.append(text)'],
    ['an import of the stream', 'import java.lang.System.out'],
    ['an import renamed', 'import java.lang.System.err as stderr'],
  ])('flags %s outside the entry point', (_name, line) => {
    expect(found(standardStreams, `${line}\n`)).toEqual([['StandardStreamOutsideEntryPoint', 1]]);
  });

  it.each([
    ['a parameter', 'fun show(out: Appendable) {\n    out.append("x")\n}\n'],
    ['a stream replaced', 'fun capture() {\n    System.setOut(stream)\n}\n'],
    ['a member named out', 'fun show(sink: Sink) = sink.out.append("x")\n'],
    ['a name that only starts like it', 'val a = System.output\n'],
    ['a comment', '// System.out.append("x")\nfun f() {}\n'],
    ['a string', 'val a = "System.out"\n'],
    ['the entry point', 'fun main() {\n    show(System.out, System.err)\n}\n'],
    ['the entry point with a reference', 'fun main() = items.forEach(System.out::println)\n'],
    [
      'an object main',
      'object Cli {\n    @JvmStatic\n    fun main(args: Array<String>) = show(System.out)\n}\n',
    ],
    [
      'a companion main',
      'class Cli {\n    companion object {\n        @JvmStatic fun main(args: Array<String>) = show(System.err)\n    }\n}\n',
    ],
    ['a Spring application', '@SpringBootApplication\nclass App {\n    val out = System.out\n}\n'],
  ])('passes %s', (_name, source) => {
    expect(found(standardStreams, source)).toEqual([]);
  });
});

describe('logTemplates with a message held in a name', () => {
  it('passes a log call that has no literal in its message', () => {
    expect(found(logTemplates, body(['log.info(user)']))).toEqual([]);
  });
});
