import {
  CANCELLATION_NOT_PROPAGATED,
  UNMAPPED_EXCEPTION,
  SWALLOWED_EXCEPTION,
  CATCH_LOG_WITHOUT_EXCEPTION,
  BLIND_SUPPRESS,
  FROZEN_DATACLASS,
  ENUM_STRING_CONSTANTS,
  NO_INLINE_SUPPRESSION,
  TODO_WITHOUT_ISSUE,
  PROCESS_ENV_ACCESS,
  ENV_NONE_ONLY_CHECK,
  PROCESS_STREAM_ACCESS,
  CLOCK_NOW,
  RANDOM_IN_DOMAIN,
  IO_IN_DOMAIN,
  LOGGER_IN_DOMAIN,
  MODULE_STATE_IN_DOMAIN,
  IMPORT_TIME_EFFECT,
  MODULE_LEVEL_MUTABLE_STATE,
  ATOMIC_UPDATE_ACROSS_AWAIT,
  UNSAFE_PATH_JOIN,
  SINGULAR_AND_PLURAL_FIELD,
  EXHAUSTIVE_ENUM_PREDICATE,
  GENERATED_MEMBER_CYCLE,
  FORWARDING_WRAPPER,
  UNUSED_OPTION,
} from '../../../catalog/rules/ids/ast-rule-ids.mts';
import { UNUSED_OPTION_FIX, UNUSED_OPTION_TEXT } from '../../../../../shared/messages/messages.mts';
import { hintText, renderMessage } from '../typed/message-views.mts';
import { RULES_TOOL } from '../../../catalog/rules/rules-tool.mts';
import { UNUSED_OPTION_SCOPES } from '../../../../../shared/unused-api/unused-api-policy.mts';
import type { HintData, RuleHint } from '../hint-types.mts';
import type { Libraries } from '../../libraries/typed/library-types.mts';

const HELPER_CHAIN = ' -> ';

function isHelperChain(subject = '') {
  return subject.includes(HELPER_CHAIN);
}

function helperTakesItToo(subject: string) {
  return isHelperChain(subject) ? ' (the helper takes it the same way)' : '';
}

function randomDescription(subject = '') {
  if (isHelperChain(subject)) {
    return `\`${subject}\` draws randomness through a project helper called from domain code`;
  }
  return subject.startsWith('import ')
    ? `\`${subject}\` brings an id or random-data library into domain code`
    : `\`${subject}()\` draws randomness in domain code`;
}

const IN_TEST = 'In a test, use `pytest.raises(SpecificError)` (`self.assertRaises` in unittest).';

const HANDLE_EXCEPTION = `Catch the specific exception and handle it, or re-raise it with its cause (\`raise DomainError(...) from error\`); \`contextlib.suppress(SpecificError)\` ignores one expected error. ${IN_TEST}`;

const CAUGHT_LOG_ADVICE: Readonly<Record<string, string>> = {
  logging:
    'Keep the traceback: `logger.exception("message")` or `logger.error("message", exc_info=True)`; the exception as an argument drops it. Re-raising after the log also passes.',
  structlog:
    'Keep the traceback: `logger.exception("event")` or `logger.error("event", exc_info=True)`; the exception as a field drops it. Re-raising after the log also passes.',
  loguru:
    'Keep the traceback: `logger.exception("message")` or `logger.opt(exception=True).error("message")`; the exception as an argument drops it. Re-raising after the log also passes.',
};

const DOMAIN_CAUGHT_LOG_ADVICE =
  'Domain code does not log: re-raise the error with its cause (`raise DomainError(...) from error`) or return a failure, and let the caller in `adapters/` or the composition root log it with its traceback.';

function isDomainPath(path = '') {
  return path.split('/').slice(0, -1).includes('domain');
}

function ownerOf(subject: string) {
  return subject.slice(0, subject.lastIndexOf('.'));
}

const PYTHON_SCOPES: Readonly<Record<string, string>> = UNUSED_OPTION_SCOPES.python;

export const STRUCTURE_HINTS: readonly RuleHint[] = [
  {
    tool: RULES_TOOL,
    rules: [CANCELLATION_NOT_PROPAGATED],
    describe: (subject) =>
      `\`${subject}\` has a path that consumes cancellation or replaces it with another error`,
    allowed:
      "After cleanup, use a bare `raise` or re-raise the unchanged caught cancellation. Keep intentional cancellation boundaries in the backend's timeout or cancellation scope; returning a failure result or chaining another error does not propagate cancellation.",
  },
  { tool: 'ruff', rules: ['E722', 'BLE001'], allowed: HANDLE_EXCEPTION },
  {
    tool: RULES_TOOL,
    rules: [UNMAPPED_EXCEPTION],
    describe: (subject) =>
      `${subject}, and no exception handler maps it to a status, so the client gets a 500`,
    allowed:
      'Register a handler for it (`@app.exception_handler(OrderNotFound)` returning a 404) or derive it from `HTTPException` with the status that fits. A handler for `Exception` counts when it checks the class with `isinstance`. An exception fits a class that only signals a server fault.',
  },
  {
    tool: RULES_TOOL,
    rules: [SWALLOWED_EXCEPTION],
    describe: (subject) =>
      `\`${subject}\` swallows the error: it only logs it or returns a default, and carries on`,
    allowed: `Re-raise it with its cause (\`raise DomainError(...) from error\`), return a failure result that carries the error (\`return Rejected(str(error))\`), or return the errors the function builds along with its result (\`return results, errors\`); logging alone is not handling. \`contextlib.suppress(SpecificError)\` ignores one expected error. ${IN_TEST}`,
  },
  {
    tool: RULES_TOOL,
    rules: [CATCH_LOG_WITHOUT_EXCEPTION],
    describe: (subject) => `\`${subject}\` logs a caught error without its traceback`,
    allowed: (_subject, libraries, path) =>
      isDomainPath(path)
        ? DOMAIN_CAUGHT_LOG_ADVICE
        : CAUGHT_LOG_ADVICE[libraries.logging ?? 'logging'],
  },
  {
    tool: RULES_TOOL,
    rules: [BLIND_SUPPRESS],
    describe: (subject) => `\`${subject}\` ignores every error`,
    allowed: `Name the expected exception: \`contextlib.suppress(KeyError)\`; or handle it or re-raise it with its cause. ${IN_TEST}`,
  },
  {
    tool: RULES_TOOL,
    rules: [FROZEN_DATACLASS],
    describe: (subject) => `Dataclass ${subject} is not frozen`,
    allowed:
      'Declare records as `@dataclass(frozen=True)` and build a changed copy with `dataclasses.replace`.',
  },
  {
    tool: RULES_TOOL,
    rules: [ENUM_STRING_CONSTANTS],
    describe: (subject) => `${subject} are string constants that belong in one enum`,
    allowed:
      'Declare an enum: `class Status(enum.StrEnum): ACTIVE = "active"` on Python 3.11+, otherwise `class Status(str, enum.Enum)`.',
  },
  {
    tool: RULES_TOOL,
    rules: [NO_INLINE_SUPPRESSION],
    describe: (subject) => `Inline suppression \`# ${subject}\``,
    allowed: 'Remove the comment and fix the code.',
  },
  {
    tool: RULES_TOOL,
    rules: [TODO_WITHOUT_ISSUE],
    describe: (subject) => `The task marker \`${subject}\` has no issue`,
    allowed:
      'Name the issue right after the marker (`# TODO(#123): ...`, `# TODO PROJ-123: ...` or a link), or delete the comment and track the work in the issue tracker.',
  },
  {
    tool: RULES_TOOL,
    rules: [PROCESS_ENV_ACCESS],
    describe: (subject) =>
      `\`${subject}\` reads the process environment outside the composition root`,
    allowed:
      'Read the environment once in the composition root (`main.py`, `settings.py`, a `composition_root/` package) and pass the values in as arguments or a frozen settings dataclass.',
  },
  {
    tool: RULES_TOOL,
    rules: [ENV_NONE_ONLY_CHECK],
    describe: (subject) =>
      `\`${subject}\` is tested only for being missing, so an empty value counts as set: \`${subject}=\` gives \`""\`, which passes \`is not None\` and \`in os.environ\` and skips a \`getenv\` default`,
    allowed:
      'Test the value for truth: `if not os.environ.get("API_URL"):`, `os.environ.get("PORT") or "8000"` instead of a default argument, or `.strip()` first when blanks count as empty. An exception fits only when an empty value is a real setting here.',
  },
  {
    tool: RULES_TOOL,
    rules: [PROCESS_STREAM_ACCESS],
    describe: (subject) => `\`${subject}\` reaches a standard stream outside the composition root`,
    allowed:
      'Take a `TextIO` parameter and write with `out.write(...)` or `print(..., file=out)`; the entry point (`main.py`, `cli.py`, a `[project.scripts]` target or the `if __name__ == "__main__":` block) passes `sys.stdout` or `sys.stderr`. For an entry point the gate does not recognize, list its file in `python.entryPoints`.',
  },
  {
    tool: RULES_TOOL,
    rules: [CLOCK_NOW],
    describe: (subject) =>
      isHelperChain(subject)
        ? `\`${subject}\` reads the clock through a project helper called from domain code`
        : `\`${subject}()\` reads the clock in domain code`,
    allowed: (subject) =>
      `Take the time as a parameter or a \`Callable[[], datetime]\`${helperTakesItToo(subject)} and call \`datetime.now(tz=UTC)\` in the composition root.`,
  },
  {
    tool: RULES_TOOL,
    rules: [RANDOM_IN_DOMAIN],
    describe: (subject) => randomDescription(subject),
    allowed: (subject) =>
      `Take the value, a \`random.Random\` or an id factory as a parameter${helperTakesItToo(subject)} and create it in the composition root.`,
  },
  {
    tool: RULES_TOOL,
    rules: [IO_IN_DOMAIN],
    describe: (subject) =>
      isHelperChain(subject)
        ? `\`${subject}\` does input or output through a project helper called from domain code`
        : `\`${subject}\` does input or output in domain code`,
    allowed: (subject) =>
      isHelperChain(subject)
        ? 'Keep `domain/` pure: call the helper from `adapters/` or the composition root and pass its result in, or define a `Protocol` in the domain, implement it in `adapters/` and pass the adapter in.'
        : 'Keep `domain/` pure: define a `Protocol` in the domain and implement it in `adapters/`, then pass the adapter in.',
  },
  {
    tool: RULES_TOOL,
    rules: [LOGGER_IN_DOMAIN],
    describe: (subject) => `\`${subject}\` is imported into domain code`,
    allowed:
      'Return a result that says what happened, or raise a domain error, and let `adapters/` or the composition root log it.',
  },
  {
    tool: RULES_TOOL,
    rules: [MODULE_STATE_IN_DOMAIN],
    describe: (subject) => `Domain code uses the module state \`${subject}\``,
    allowed:
      'Receive the state as a parameter and return the new value; the composition root creates the object and passes it in.',
  },
  {
    tool: RULES_TOOL,
    rules: [IMPORT_TIME_EFFECT],
    describe: (subject) =>
      isHelperChain(subject)
        ? `\`${subject}\` runs an external effect when the module is imported, so every import, tests included, performs it`
        : `\`${subject}()\` runs when the module is imported, so every import, tests included, performs it`,
    allowed:
      'Move the call into a function and call that from the composition root (`main.py`, a `create_app` factory) or under `if __name__ == "__main__":`, passing the result in.',
  },
  {
    tool: RULES_TOOL,
    rules: [MODULE_LEVEL_MUTABLE_STATE],
    describe: (subject) => `\`${subject}\` changes a module-level collection`,
    allowed:
      'Keep the state in an object that is created in the composition root and passed in, or build a new immutable value and return it. A registry filled once at import time (a decorator that adds the function to a table) is not run-time state; the exception route below covers its path.',
  },
  {
    tool: RULES_TOOL,
    rules: [ATOMIC_UPDATE_ACROSS_AWAIT],
    describe: (subject) =>
      `\`${subject}\` is updated from a value read before an \`await\`: another task can change it while this one is suspended, and the write then overwrites that change`,
    allowed:
      'Await the new value into a local first and read and write the shared state in one step with no `await` between them (`delta = await fetch()` then `self.total += delta`), or serialize the whole update with one lock that every task shares (`self.lock = asyncio.Lock()` in `__init__`, then `async with self.lock:`); a lock or semaphore built in the method, a semaphore of more than one slot and a lock passed in are not proof.',
  },
  {
    tool: RULES_TOOL,
    rules: [UNSAFE_PATH_JOIN],
    describe: (subject) =>
      `\`${subject}()\` builds a file path from its input without a containment check`,
    allowed:
      'Resolve the path and check it stays inside the base before using it: `target = (base / name).resolve()`, then `if not target.is_relative_to(base.resolve()): raise ValueError(...)`.',
  },
  {
    tool: RULES_TOOL,
    rules: [SINGULAR_AND_PLURAL_FIELD],
    describe: (subject, _libraries, data) =>
      `Optional ${hintText(data, 'kind')} \`${hintText(data, 'singular')}\` and \`${hintText(data, 'plural')}\` of \`${ownerOf(subject)}\` are two ways to pass the same data`,
    referenceData: { singular: '<item>', plural: '<items>', kind: 'fields' },
    allowed: 'Keep the plural one and pass a single item as a one-element list.',
  },
  {
    tool: RULES_TOOL,
    rules: [EXHAUSTIVE_ENUM_PREDICATE],
    describe: (_subject: string, _libraries: Libraries, data: HintData): string => {
      const union = hintText(data, 'union');
      const name = union === 'the Literal' ? union : `\`${union}\``;
      return `These comparisons list only some members of ${name}, so a member added later is silently classified as the default`;
    },
    referenceData: { union: '<enum>' },
    allowed:
      'Classify every member with a `match` that ends in `case _: assert_never(value)` (or an `if`/`elif` chain that ends in `else: assert_never(value)`), so the type checker fails when a member is added.',
  },
  {
    tool: RULES_TOOL,
    rules: [GENERATED_MEMBER_CYCLE],
    describe: (subject, _libraries, data) =>
      `The generated \`==\` and \`hash()\` can follow \`${subject}\` around the cycle ${hintText(data, 'cycle')}, so comparing or hashing two objects of the cycle recurses until RecursionError`,
    referenceData: { cycle: '<Class>.<field> -> <Other>.<back> -> <Class>' },
    allowed:
      'Leave the back reference out of the comparison: `field(compare=False)` in a dataclass, `attrs.field(eq=False)` in an attrs class. A field that only ever points down a tree, never back up, is the intended case.',
  },
  {
    tool: RULES_TOOL,
    rules: [FORWARDING_WRAPPER],
    describe: (subject, _libraries, data) =>
      `\`${subject}\` only forwards its parameters to \`${hintText(data, 'target')}\`, with the same parameter and return types`,
    referenceData: { target: '<target>' },
    allowed:
      'Call the target directly and delete the wrapper; to keep the name, import the target under it (`from module import target as name`) or bind it (`name = target`).',
  },
  {
    tool: RULES_TOOL,
    rules: [UNUSED_OPTION],
    describe: (subject, _libraries, data) =>
      renderMessage(UNUSED_OPTION_TEXT, {
        name: subject,
        scope: PYTHON_SCOPES[hintText(data, 'scope')],
      }),
    referenceData: { scope: 'private' },
    allowedFor: (data) =>
      renderMessage(UNUSED_OPTION_FIX, { scope: PYTHON_SCOPES[hintText(data, 'scope')] }),
    exception: 'top-level',
  },
];
