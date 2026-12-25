# Errors

Part of the [nitpicker-typescript](../SKILL.md) skill. Write these forms from the start; the gate is a backstop.

- `domain/` returns expected failures as discriminated unions (`{ kind: 'empty-name' }`), never
  throws them. Success is a `kind` member too: never `T | Failure` narrowed with `typeof`, never
  `Failure | undefined`.
- A `catch` returns a failure result (carrying the caught error only if something reads it) or
  rethrows an `Error` subclass with `{ cause: error }`, which a test asserts. Keep the `try` around
  the call that throws:
  `try { return schema.safeParse(JSON.parse(text)); } catch { return { kind: 'malformed-json' }; }`.
- Logging a caught error is not handling it: a `catch` that only logs, voids or formats the error, or returns a default, is
  reported (`nitpicker/no-silent-catch`). Throw, return a failure result, answer with an error response, or record the failure (`ok = false`,
  `failed++`, `String(error)` stored, sent or returned). An empty or log-only `catch` passes only when the very next
  statement after the `try` is a failure answer (`throw`, `Promise.reject`, a failure result). Only `console` and `logger`-style receivers (`logger`, `req.log`) count as logs.
- Log a failure once: a `catch` that logs the error at `warn` or `error` level and then throws it (or a wrapper
  around it) reports one failure twice (`nitpicker/no-log-and-rethrow`). Throw with `{ cause: error }` and let the
  handler that deals with it log it, or log it and handle it here without throwing.
- With no caught error, throw `new XError(message)` without `cause`.
- A NestJS exception a handler can throw maps to a status: extend `HttpException` or a subclass
  (`class OrderNotFound extends NotFoundException {}`), or catch it in a filter registered through
  `APP_FILTER` (`nitpicker/no-unmapped-exception`).
- Handle malformed input only as the ticket says; don't silently drop entries.
