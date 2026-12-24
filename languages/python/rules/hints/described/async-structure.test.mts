import { describe, expect, it } from 'vitest';
import { describeRuleFinding } from '../../typed/rule-hint-views.mts';
import { allowedForm } from './test-support/allowed-form.mts';

const pending = (end: string) =>
  `${end}, but the tasks still pending keep running: nothing cancels, awaits or hands them on`;

describe('async, recursion and smell descriptions', () => {
  it.each([
    [
      'timeout-abandons-operation',
      'asyncio.wait(tasks, return_when=FIRST_EXCEPTION)',
      pending(
        '`asyncio.wait(tasks, return_when=FIRST_EXCEPTION)` returns as soon as a task raises',
      ),
    ],
    [
      'timeout-abandons-operation',
      'asyncio.wait(tasks, return_when=FIRST_COMPLETED)',
      pending(
        '`asyncio.wait(tasks, return_when=FIRST_COMPLETED)` returns as soon as the first task finishes',
      ),
    ],
    [
      'timeout-abandons-operation',
      'asyncio.wait(tasks, timeout=1)',
      pending('`asyncio.wait(tasks, timeout=1)` returns when its timeout passes'),
    ],
    [
      'timeout-abandons-operation',
      'asyncio.wait(t, timeout=1, return_when=FIRST_EXCEPTION)',
      pending(
        '`asyncio.wait(t, timeout=1, return_when=FIRST_EXCEPTION)` returns when its timeout passes or a task raises',
      ),
    ],
    [
      'timeout-abandons-operation',
      'asyncio.wait_for(asyncio.shield(task), 1)',
      '`asyncio.wait_for(asyncio.shield(task), 1)` gives up after the timeout, but the shield keeps the task running and nothing cancels or awaits it afterwards',
    ],
    [
      'timeout-scope-path-without-checkpoint',
      'run: work()',
      '`run` has a path that runs `work()` without reaching a checkpoint (an `await` that suspends, `async with` or `async for`), so its timeout or cancellation cannot interrupt that path',
    ],
    [
      'timeout-scope-path-without-checkpoint',
      'run',
      '`run` has a path that runs `` without reaching a checkpoint (an `await` that suspends, `async with` or `async for`), so its timeout or cancellation cannot interrupt that path',
    ],
    [
      'self-recursion',
      'walk',
      '`walk` calls itself, and a walk over input of unknown depth overflows the stack with RecursionError',
    ],
    [
      'self-recursion',
      'even <-> odd',
      '`even` and `odd` call each other, and a walk over input of unknown depth overflows the stack with RecursionError',
    ],
    [
      'unbounded-fan-out',
      'gather\u001forders\u001fsend\u001fpublish\u001fmessage',
      '`gather` starts `send` (which publishes through `publish`) for every element of `orders` at once',
    ],
    [
      'unbounded-fan-out',
      'gather\u001forders\u001ffetch\u001fclient.get\u001f',
      '`gather` starts `fetch` (which calls `client.get`) for every element of `orders` at once',
    ],
    [
      'unbounded-fan-out',
      'gather\u001forders\u001ffetch',
      '`gather` starts `fetch` for every element of `orders` at once',
    ],
    [
      'skipped-test-without-reason',
      'return in test_a',
      '`return in test_a` skips the rest of a test without saying so',
    ],
    [
      'skipped-test-without-reason',
      'pytest.mark.xfail',
      '`pytest.mark.xfail` marks a test as expected to fail without a reason',
    ],
    ['skipped-test-without-reason', 'pytest.skip', '`pytest.skip` skips a test without a reason'],
    [
      'forwarding-method-alias',
      'load -> _load',
      '`load` only forwards its parameters to `_load` and has the same signature',
    ],
    [
      'forwarding-method-alias',
      'load',
      '`load` only forwards its parameters to `` and has the same signature',
    ],
  ])('describe %s for %s', (rule, subject, description) => {
    expect(describeRuleFinding(rule, subject)).toBe(description);
  });
});

describe('async, recursion and smell allowed forms', () => {
  const cancelShield =
    'Cancel or await the task in the timeout path (`except asyncio.TimeoutError: task.cancel(); raise`), or drop the shield so `asyncio.wait_for` (or `async with asyncio.timeout(seconds):`) cancels the work on timeout.';
  const cancelPending =
    'Cancel what is still pending (`for task in pending: task.cancel()`, then `await asyncio.gather(*pending, return_exceptions=True)`) or hand the set to an owner that does; or bound the work with `asyncio.wait_for(task, timeout)`, `async with asyncio.timeout(seconds):` or a `TaskGroup`, which cancel it.';
  const fanOut = (target: string) =>
    `A large collection exhausts ${target} connections or rate limit. Hold one \`asyncio.Semaphore(8)\` created outside the tasks with \`async with limit:\` around each call, gather fixed-size slices (\`items[i : i + 20]\`), or make one batch call when the API has one.`;

  it.each([
    [
      'task-outlives-resource',
      'session passed to asyncio.create_task',
      'Open the resource around the whole task group, or inside the child task, or await the task before the block ends.',
    ],
    [
      'task-outlives-resource',
      'session used by group.start_soon',
      'Open the resource around the whole task group, or inside the child task.',
    ],
    ['timeout-abandons-operation', 'asyncio.wait_for(asyncio.shield(t), 1)', cancelShield],
    ['timeout-abandons-operation', 'asyncio.wait(tasks, timeout=1)', cancelPending],
    ['unbounded-fan-out', 'gather\u001fa\u001fb\u001f\u001fmessage', fanOut("the broker's")],
    ['unbounded-fan-out', 'gather\u001fa\u001fb', fanOut("the remote service's")],
    ['forwarding-method-alias', 'load', 'Call the target method directly and delete the alias.'],
    ['forwarding-method-alias', 'load -> _load', 'Rename `_load` to `load` and delete the alias.'],
    ['forwarding-method-alias', '__load -> fetch', 'Call `fetch` directly and delete the alias.'],
    [
      'forwarding-method-alias',
      'load -> __fetch',
      'Rename `__fetch` to `load` and delete the alias.',
    ],
  ])('name the allowed form of %s for %s', (rule, subject, form) => {
    expect(allowedForm(rule, subject)).toBe(form);
  });
});

describe('structure descriptions', () => {
  it.each([
    [
      'clock-now',
      'stamp -> now',
      '`stamp -> now` reads the clock through a project helper called from domain code',
    ],
    ['clock-now', 'datetime.now', '`datetime.now()` reads the clock in domain code'],
    [
      'random-in-domain',
      'token -> make',
      '`token -> make` draws randomness through a project helper called from domain code',
    ],
    [
      'random-in-domain',
      'import uuid',
      '`import uuid` brings an id or random-data library into domain code',
    ],
    ['random-in-domain', 'random.random', '`random.random()` draws randomness in domain code'],
    [
      'io-in-domain',
      'load -> read',
      '`load -> read` does input or output through a project helper called from domain code',
    ],
    ['io-in-domain', 'open', '`open` does input or output in domain code'],
    [
      'import-time-effect',
      'setup -> connect',
      '`setup -> connect` runs an external effect when the module is imported, so every import, tests included, performs it',
    ],
    [
      'import-time-effect',
      'connect',
      '`connect()` runs when the module is imported, so every import, tests included, performs it',
    ],
  ])('describe %s for %s', (rule, subject, description) => {
    expect(describeRuleFinding(rule, subject)).toBe(description);
  });

  it.each([
    [
      { union: 'the Literal' },
      'These comparisons list only some members of the Literal, so a member added later is silently classified as the default',
    ],
    [
      { union: 'Color' },
      'These comparisons list only some members of `Color`, so a member added later is silently classified as the default',
    ],
  ])('describe a partial enum predicate over %o', (data, description) => {
    expect(describeRuleFinding('exhaustive-enum-predicate', 'x', { data })).toBe(description);
  });

  const clock = (helper: string) =>
    `Take the time as a parameter or a \`Callable[[], datetime]\`${helper} and call \`datetime.now(tz=UTC)\` in the composition root.`;
  const random = (helper: string) =>
    `Take the value, a \`random.Random\` or an id factory as a parameter${helper} and create it in the composition root.`;
  const helperNote = ' (the helper takes it the same way)';

  it.each([
    ['clock-now', 'stamp -> now', clock(helperNote)],
    ['clock-now', 'datetime.now', clock('')],
    ['random-in-domain', 'token -> make', random(helperNote)],
    ['random-in-domain', 'random.random', random('')],
    [
      'io-in-domain',
      'load -> read',
      'Keep `domain/` pure: call the helper from `adapters/` or the composition root and pass its result in, or define a `Protocol` in the domain, implement it in `adapters/` and pass the adapter in.',
    ],
    [
      'io-in-domain',
      'open',
      'Keep `domain/` pure: define a `Protocol` in the domain and implement it in `adapters/`, then pass the adapter in.',
    ],
  ])('name the allowed form of %s for %s', (rule, subject, form) => {
    expect(allowedForm(rule, subject)).toBe(form);
  });
});

describe('lookup, composition and container descriptions', () => {
  it.each([
    [
      'service-locator-lookup',
      'container.resolve(Mailer)',
      '`container.resolve(Mailer)` looks a service up in a dependency-injection container, which hides what this code needs and fails only when it runs, if the registration is missing',
    ],
    [
      'service-locator-lookup',
      'mailer via container.resolve in di.py',
      '`mailer()` looks a service up in a dependency-injection container behind a helper: it calls `container.resolve` in di.py, which hides what this code needs and fails only when it runs, if the registration is missing',
    ],
    [
      'branch-in-composition-root',
      'if',
      'The composition root contains an `if`, but it should only wire features together',
    ],
    [
      'branch-in-composition-root',
      'a try',
      'The composition root contains a try, but it should only wire features together',
    ],
    [
      'null-valued-input-key',
      'in|"k" in body',
      '`"k" in body` is also true when the key is present with `null`, and the read after it then gets `None`',
    ],
    [
      'null-valued-input-key',
      'setdefault|body.setdefault("k", 0)',
      '`body.setdefault("k", 0)` stores the default only when the key is missing: a key present with `null` keeps `None`',
    ],
    [
      'null-valued-input-key',
      'get|body.get("n", 0)|number',
      '`body.get("n", 0)` falls back to its default only when the key is missing: a key sent with `null` returns `None`, which then reaches code that expects a value, and `or 0` would also replace a real `0`, so test for `None` instead',
    ],
    [
      'null-valued-input-key',
      'get|body.get("n", "")',
      '`body.get("n", "")` falls back to its default only when the key is missing: a key sent with `null` returns `None`, which then reaches code that expects a value',
    ],
    [
      'missing-key-subscript',
      'token|header["kid"]',
      '`header["kid"]` raises `KeyError` for a token header that lacks the key, read before the token is rejected, and the request or the update fails with it',
    ],
    [
      'missing-key-subscript',
      'other|data["k"]',
      '`data["k"]` raises `KeyError` for a key that is not there, and the request or the update fails with it',
    ],
  ])('describe %s for %s', (rule, subject, description) => {
    expect(describeRuleFinding(rule, subject)).toBe(description);
  });
});
