import * as astRules from '../../../catalog/rules/ids/ast-rule-ids.mts';
import { RULES_TOOL } from '../../../catalog/rules/rules-tool.mts';
import { fanOutAllowed, fanOutDescription, uncollectedAllowed } from './ast-smell-advice.mts';
import type { RuleHint } from '../hint-types.mts';

function aliasParts(subject: string) {
  return subject.split(' -> ');
}

function visibility(name: string) {
  if (name.startsWith('__')) {
    return 2;
  }
  return name.startsWith('_') ? 1 : 0;
}

const EXPECTED_FAILURES = /xfail|expectedFailure/u;

function skipDescription(subject = '') {
  if (subject.startsWith('return in ')) {
    return `\`${subject}\` skips the rest of a test without saying so`;
  }
  return EXPECTED_FAILURES.test(subject)
    ? `\`${subject}\` marks a test as expected to fail without a reason`
    : `\`${subject}\` skips a test without a reason`;
}

function copiedConstantAllowed(subject = '') {
  const name = subject.split(' ')[0] || 'NAME';
  return `Use \`${name}\` (or an expression on it, such as \`${name} + 1\`). If the value is a contract the test pins on purpose, assert it next to the constant (\`assert ${name} == <value>\`).`;
}

function skipAllowed(subject = '') {
  if (subject.startsWith('return in ')) {
    return 'Skip on a real condition: `@pytest.mark.skipif(sys.platform == "win32", reason="posix only")`, or `if not has_gpu(): pytest.skip("needs a GPU")` (`self.skipTest("...")` in unittest); or fix or delete the test.';
  }
  if (EXPECTED_FAILURES.test(subject)) {
    return 'Give the reason and the expected error: `@pytest.mark.xfail(reason="bug 123", raises=ZeroDivisionError, strict=True)`; or fix or delete the test.';
  }
  if (subject.startsWith('unittest.') || subject === 'skipTest()' || subject === 'SkipTest') {
    return 'Skip on a real condition and give the reason: `@unittest.skipUnless(HAS_DATABASE, "needs the staging database")`, or `self.skipTest("...")` inside the condition; or fix or delete the test.';
  }
  return 'Skip on a real condition and give the reason: `@pytest.mark.skipif(sys.platform == "win32", reason="posix only")`, `pytest.importorskip("numpy")` or `if not has_gpu(): pytest.skip("needs a GPU")`; or fix or delete the test.';
}

export const SMELL_HINTS: readonly RuleHint[] = [
  {
    tool: RULES_TOOL,
    rules: [astRules.UNCLOSED_INLINE_RESOURCE],
    describe: (subject) =>
      `\`${subject}\` opens a file, socket or connection and uses it in the same expression, so nothing closes it`,
    allowed: (subject) =>
      subject === 'connect()'
        ? 'Close the connection with `with contextlib.closing(sqlite3.connect(path)) as connection:`; `with sqlite3.connect(path)` alone only commits or rolls back and leaves the connection open.'
        : 'Open it in a `with` block (`with open(path, encoding="utf-8") as handle: data = json.load(handle)`), or read the whole file with `Path(path).read_text(encoding="utf-8")` or `read_bytes()`. Without `with`, only the garbage collector closes the handle: CPython does it when the last reference goes, PyPy later, an exception that keeps the frame alive holds it open, and Python warns with `ResourceWarning` when warnings are on (`-X dev`, pytest). `contextlib.closing(...)` and `ExitStack.enter_context(...)` also pass.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.REGEX_UNESCAPED_VALUE],
    describe: (subject) =>
      `\`${subject}\` is built into a regex pattern unescaped, so a \`.\`, \`|\`, \`$\` or other metacharacter in it changes what matches`,
    allowed:
      'Escape the value first (`re.compile(rf"^/{re.escape(name)}/\\d+$")`), compare plain text with `in`, `startswith` or `==`, or pass a value that is meant as a whole pattern to `re.compile(pattern)` on its own.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.SHELL_COMMAND],
    describe: (subject) => `\`${subject}\` runs a command through a shell`,
    allowed:
      'Run the program directly with the arguments as a list and leave the shell out: `subprocess.run(["git", "status"], check=True)`; `shell=False` is the default.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.REPEATED_STRING_LITERAL],
    describe: (subject) => `The string "${subject}" is repeated three times or more`,
    allowed:
      'Name it once as a constant (`PENDING = "pending"`), or as a member of an enum when the strings form a set of states.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.GENERIC_NAME],
    describe: (subject) => `\`${subject}\` has a generic name`,
    allowed:
      'Name it for its job (`price_rounding.py`, `OrderRepository`); shared logic that belongs to no feature lives in `shared/` under a name that says what it does.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.BOOLEAN_FLAG_PARAMETER],
    describe: (subject) => `\`${subject}\` switches a public function between two behaviors`,
    allowed:
      'Make the flag keyword-only, `def send(message, *, urgent=False)`, split the function into two named for each behavior, or pass an enum. click, typer and FastAPI pass options by keyword, so `def command(*, verbose: bool)` works there. A method that overrides a base class takes `@typing.override` (`typing_extensions.override` before Python 3.12), which lifts the rule.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.HARDCODED_SECRET],
    describe: (subject) => `The value of \`${subject}\` is a hardcoded secret`,
    allowed:
      'Read the secret from the environment in the composition root (`os.environ["API_TOKEN"]`) and pass it in; keep placeholders such as `"changeme"` out of production code.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.CREDENTIAL_SHAPE],
    describe: () => 'A string has the shape of a credential',
    allowed:
      'Read the credential from the environment in the composition root and pass it in; never commit a key, token, private key or URL with a password.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.SECRET_IN_LOG],
    describe: (subject) => `\`${subject}\` is a secret and is passed to a log call`,
    allowed:
      'Log that it is set (`logger.info("token set: %s", token is not None)`) or a masked tail, never the value.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.REUSABLE_OBJECT_PER_CALL],
    describe: (subject) =>
      `\`${subject}\` is built on every call, though it is safe to share once built and costly to build`,
    allowed:
      'Build it once at module level (`ORDERS = TypeAdapter(list[Order])`), in `__init__`, or in a `functools.cache` factory keyed by what varies.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.UNBOUNDED_FAN_OUT],
    describe: fanOutDescription,
    allowed: fanOutAllowed,
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.SKIPPED_TEST_WITHOUT_REASON],
    describe: (subject) => skipDescription(subject),
    allowed: (subject) => skipAllowed(subject),
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.SLEEP_IN_TEST],
    describe: (subject) => `\`${subject}\` waits for real time in a test`,
    allowed:
      "Control the clock instead of waiting: inject a fake clock or patch `time.sleep` with `monkeypatch`. To wait for a condition, poll it in a loop until a deadline (`while not ready():` with a `time.monotonic()` check and a short sleep) or use the library's wait helper, such as Playwright's `expect(locator).to_be_visible()`.",
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.RETRY_IN_TEST],
    describe: (subject) => `\`${subject}\` runs a failing test again`,
    allowed:
      'Remove the retry: a test that passes on a later attempt hides a flaky or racy test. Fix the cause, such as waiting on the condition instead of a fixed delay or isolating shared state.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.MOCKED_SUBJECT_IN_TEST],
    describe: (subject) =>
      `\`${subject}\` is part of the module this test is named after, so the test replaces the code it should check`,
    allowed:
      'Run the real code: pass its collaborators in (a parameter, a constructor argument or a fixture) and give the test a fake of them, test a helper through the public function that calls it, and patch only what the module imports (`patch("shop.cart.requests.get")`).',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.NEGATIVE_WAIT_IN_TEST],
    describe: (subject) =>
      `\`${subject}\` proves that nothing happens by waiting out its timeout, so the test is slow and depends on the delay`,
    allowed:
      'Check the state at once (`assert not event.is_set()`, `assert queue.empty()`), or control the clock or scheduler the code waits on, move it past the delay and assert right away.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.TAUTOLOGICAL_ASSERT],
    describe: (subject) => `\`${subject}\` can never fail`,
    allowed:
      'Assert on the result of the code under test: `assert total(order) == Decimal("12.50")`.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.FLOAT_EQUALITY_IN_TEST],
    describe: (subject) =>
      `\`${subject}\` is compared exactly in a test, so rounding makes it fail`,
    allowed:
      'Compare with a tolerance: `assert total == pytest.approx(0.3)` (it also takes lists and dicts), `math.isclose(total, 0.3)`, or `self.assertAlmostEqual(total, 0.3)`.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.WEAK_ASSERTION],
    describe: (subject) => `\`${subject}\` passes for almost any value`,
    allowed:
      'Assert the exact value, contents or length, or the call arguments: `assert rows == expected`, `m.assert_called_once_with(order_id)`.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.TEST_WITHOUT_ASSERTION],
    describe: (subject) => `Test \`${subject}\` has no assertion`,
    allowed:
      'Assert the outcome: `assert result == expected`, `with pytest.raises(SomeError):`, or call one of the assertion helpers the project tests use.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.COPIED_CONSTANT_IN_TEST],
    describe: (subject) =>
      `This literal copies ${subject}: when the constant changes, the test keeps checking the old value or stops testing the case it was written for`,
    allowed: (subject) => copiedConstantAllowed(subject),
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.REAL_CLOCK_IN_TEST],
    describe: (subject) => `\`${subject}()\` reads the real clock in a test`,
    allowed:
      'Freeze or inject the time: pass a fixed aware `datetime` in (`datetime(2026, 1, 1, tzinfo=timezone.utc)`), use `freezegun` or `time_machine`, or patch the clock with `monkeypatch`.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.RANDOM_IN_TEST],
    describe: (subject) => `\`${subject}()\` draws random values in a test`,
    allowed:
      'Use fixed values, or seed the generator (`random.Random(42)`) and pass it in, so a failure reproduces.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.GLOBAL_STATE_LEAK_IN_TEST],
    describe: (subject) =>
      `\`${subject}\` changes process-wide state in a test and nothing puts it back, so the tests after it depend on the order they run in`,
    allowed:
      'Let pytest undo it: `monkeypatch.setenv`, `monkeypatch.setattr` or `mock.patch.dict(os.environ, ...)`, or save the old value and restore it in `finally`, after `yield` in a fixture, or in `tearDown`.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.SHARED_TEST_STATE],
    describe: (subject) =>
      `a test changes \`${subject}\`, which every test of the module or class shares, so the tests depend on the order they run in`,
    allowed:
      'Build the state in the test or in a function-scoped fixture, or reset it before every test: `.clear()` or reassign it in an `autouse` fixture, `setup_method` or `setUp`. State built once in a session or module fixture is fine while the tests only read it.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.NETWORK_IN_TEST],
    describe: (subject) => `\`${subject}\` reaches the network in a unit test`,
    allowed:
      'Replace the network with a fake: patch the client with `monkeypatch`, use `responses` or `respx`, or move the test to an `integration/` folder.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.SERVER_OR_CONTAINER_PER_TEST],
    describe: (subject) =>
      `\`${subject}()\` starts a container, server, process or git repository for each test`,
    allowed:
      'Start it once: a `scope="session"` or `scope="module"` fixture that resets its state between tests, or `setup_class`/`setUpClass`. Or test the logic against an in-memory implementation and keep the real transport for transport tests. An exception fits only when each test needs a fresh instance.',
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.UNCOLLECTED_TESTS],
    describe: (subject) => `\`${subject}\` defines tests that the test run does not collect`,
    allowed: (subject) => uncollectedAllowed(subject),
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.TEST_HELPER_IN_SOURCE],
    describe: (subject) => `\`${subject}\` is test support inside the production source`,
    allowed:
      "Move test helpers and fixtures into the tests folder (`tests/support/`, `conftest.py`) so they do not ship with the package. A library's public `testing` module is allowed when the package `__init__.py` imports it or lists it in `__all__`.",
  },
  {
    tool: RULES_TOOL,
    rules: [astRules.FORWARDING_METHOD_ALIAS],
    describe: (subject: string): string => {
      const [name = '', target = ''] = aliasParts(subject);
      return `\`${name}\` only forwards its parameters to \`${target}\` and has the same signature`;
    },
    allowed: (subject = ''): string => {
      const [name = '', target] = aliasParts(subject);
      if (target === undefined) {
        return 'Call the target method directly and delete the alias.';
      }
      return visibility(name) < visibility(target)
        ? `Rename \`${target}\` to \`${name}\` and delete the alias.`
        : `Call \`${target}\` directly and delete the alias.`;
    },
  },
];
