# Errors

Part of the [nitpicker-java](../SKILL.md) skill. Write these forms from the start; the gate is a backstop.

- Never swallow: no empty `catch` (PMD `EmptyCatchBlock` and Checkstyle both fail it). A `catch`
  returns a failure value, logs and recovers, or rethrows with the cause:
  `throw new IllegalStateException("bad quantity " + text, e);` (`PreserveStackTrace`).
- A `catch` that only logs, prints or returns a default and carries on fails
  (`pmd/CatchOnlyLogsOrReturnsDefault`, main sources): rethrow with the cause
  (`throw new OrderException(message, e);`), return a failure result that carries the exception, or answer
  with an error response. An interrupt and a retry loop are left alone.
- Log a failure once: a `catch` that logs the exception at warn or error level and then throws it (or a new
  exception that wraps it) reports it twice (`pmd/LogAndRethrow`). Throw with the cause and let the handler log
  it, or log it and handle it here without throwing; a debug or trace log is fine.
- A `catch (InterruptedException e)` calls `Thread.currentThread().interrupt()` or rethrows; returning a
  default or logging alone loses the interrupt (`pmd/SwallowedInterrupt`).
- A log call at warn level or above in a `catch` passes the caught exception, so the stack trace is kept
  (`pmd/CatchLogWithoutException`): SLF4J and Log4j 2 take it last, `log.warn("could not load {}", id, e)`;
  JBoss Logging and Quarkus Log take it first in the formatted forms, `log.warnf(e, "could not load %s", id)`;
  `java.util.logging` and `System.Logger` use `log(Level.WARNING, "could not load", e)`.
- Catch the narrowest type: `catch (NumberFormatException e)`. `catch (Exception)`,
  `catch (RuntimeException)`, `catch (Throwable)` and `catch (NullPointerException)` fail. Keep
  the `try` around the one call that throws.
- A timeout stops waiting, not the work (`pmd/timeout-abandons-operation`): in the `TimeoutException`
  handler of `future.get(1, SECONDS)` call `cancel(true)` on that future (not `cancel(false)` or
  `shutdown()`) or rethrow. A `supplyAsync` or `runAsync` future never interrupts its task, with
  `get`, `orTimeout`, `completeOnTimeout` or `cancel(true)`: submit the work to an `ExecutorService`
  and cancel the `Future` it returns.
- A project exception a controller can throw maps to a status: an `@ExceptionHandler` for it (or a
  base class) in a `@RestControllerAdvice`, or `@ResponseStatus` on the class
  (`archunit/spring-unmapped-exception`).
- Expected failures are values: a `sealed interface` result returning
  `new QuantityParse.Invalid(text)` beats throwing.
