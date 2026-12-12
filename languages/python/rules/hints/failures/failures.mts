import {
  RESET_SKIPPED_ON_FAILURE,
  EXCEPT_MISSES_RAISED_EXCEPTION,
  ASSERT_ON_EXTERNAL_STATE,
  WARNING_FILTER_IN_FUNCTION,
  EXIT_STATUS_ZERO_ON_FAILURE,
} from '../../../catalog/rules/ids/runtime-rule-ids.mts';
import { LOG_AND_RETHROW } from '../../../catalog/rules/ids/ast-rule-ids.mts';
import { RULES_TOOL } from '../../../catalog/rules/rules-tool.mts';
import type { RuleHint } from '../hint-types.mts';

export const FAILURE_HINTS: readonly RuleHint[] = [
  {
    tool: RULES_TOOL,
    rules: [RESET_SKIPPED_ON_FAILURE],
    describe: (subject) =>
      `\`${subject}\`: the undo step is not in a \`finally\`, so when the code between them raises it never runs and the state stays set for every later call`,
    allowed:
      'Put the undo step in `finally`: `token = var.set(value)`, then `try: yield` (or the work) and `finally: var.reset(token)`. In a context manager that holds several undo steps, register each one with `contextlib.ExitStack().callback(...)`, or write a class with `__exit__`.',
  },
  {
    tool: RULES_TOOL,
    rules: [EXCEPT_MISSES_RAISED_EXCEPTION],
    describe: (subject) => {
      const [call = '', missing = ''] = subject.split(' misses ');
      const fix =
        missing === 'ValueError'
          ? 'catch the common base, `except ValueError` (it covers `JSONDecodeError` and `UnicodeDecodeError`)'
          : `add \`${missing}\` to the handler`;
      return `\`${call}\` can also raise ${missing}, which the \`except\` clause does not list: that failure escapes the handler and crashes the request or task instead of taking the fallback or error path; ${fix}`;
    },
    allowed:
      'Catch the common base: `except ValueError` for `json.loads` and `request.json()` (it covers `JSONDecodeError` and `UnicodeDecodeError`), `except (ValueError, TypeError, OverflowError)` for `timedelta(**value)` built from input. `except Exception` fits when any failure should take the same path.',
  },
  {
    tool: RULES_TOOL,
    rules: [ASSERT_ON_EXTERNAL_STATE],
    describe: (subject) => {
      const [checked = '', source = ''] = subject.split('|');
      const origin = /[)\]]$/.test(source) ? `\`${source}\`` : `the nullable field \`${source}\``;
      return `\`assert ${checked}\` checks a value that comes from outside this function (${origin}): when it is missing the request or job crashes with an \`AssertionError\` instead of handling it, and \`python -O\` removes the check`;
    },
    allowed:
      'Handle the missing value: `if schedule is None: return None`, or raise a domain error (`raise NotFound(...)`, `raise HTTPException(404)`), or use the value only when present (`schedule.name if schedule else None`). Keep `assert` for a value this function just built.',
  },
  {
    tool: RULES_TOOL,
    rules: [WARNING_FILTER_IN_FUNCTION],
    describe: (subject) =>
      `\`${subject}\` changes the warning filters of the whole process from inside a function: with several threads one thread's restore undoes another's filter, so warnings are lost or shown at random, and saving and restoring the filters costs time on every call`,
    allowed:
      'Fix the call that warns, or warn with a targeted category (`warnings.warn(message, MyDeprecationWarning, stacklevel=2)`) and let the caller filter it. Set filters once at program start: in `main()`, a `__main__` module, a console-script entry point or `-W` / `PYTHONWARNINGS`. In tests use `pytest.warns` or a `filterwarnings` mark.',
  },
  {
    tool: RULES_TOOL,
    rules: [EXIT_STATUS_ZERO_ON_FAILURE],
    describe: (subject) => {
      const [text = '', reason = ''] = subject.split('|');
      if (reason === 'returncode') {
        return `\`${text}\` runs a program in a command and never reads its exit status, so the command exits 0 even when the program failed and scripts and CI jobs treat the run as a success`;
      }
      if (reason === 'flag') {
        return `\`${text}\` is read only to print the failure: the command still exits with status 0, so scripts and CI jobs treat the failed run as a success`;
      }
      const place = reason === 'except' ? 'in an `except` block' : 'right after an error message';
      return `\`${text}\` ${place} ends the program with status 0, so scripts and CI jobs treat the failure as a success`;
    },
    allowed:
      'Exit with a non-zero status: `raise SystemExit(1)`, `raise SystemExit(f"Invalid arguments: {err}")` (a message exits with status 1) or `sys.exit(1)`, or raise `click.ClickException(...)` or `typer.Exit(code=1)`. Run a program with `subprocess.run(..., check=True)` or end with `sys.exit(result.returncode)`; after a failed result, exit non-zero instead of only printing it.',
  },
  {
    tool: RULES_TOOL,
    rules: [LOG_AND_RETHROW],
    describe: (subject) =>
      `\`${subject}\` logs the caught error and then the handler raises it, so one failure is reported twice: here and again where it is finally handled, and the log shows an error even when a caller handles it on purpose`,
    allowed:
      'Log it once: raise with the cause (`raise DomainError(...) from error`, or a bare `raise`) and let the handler that deals with it log it, or log it here and handle it (a fallback or an error response) without raising. A debug or info log is fine.',
  },
];
