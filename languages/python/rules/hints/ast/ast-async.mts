import {
  TASK_OUTLIVES_RESOURCE,
  UNSHIELDED_CLEANUP_AWAIT,
  TIMEOUT_ABANDONS_OPERATION,
  LOCK_ORDER_INVERSION,
  INCONSISTENT_ATTRIBUTE_LOCKING,
  SUBPROCESS_WITHOUT_TIMEOUT,
  BLOCKING_HELPER_IN_ASYNC,
  UNBOUNDED_WAIT,
  TIMEOUT_SCOPE_PATH_WITHOUT_CHECKPOINT,
  FUTURE_WITHOUT_EXCEPTION,
} from '../../../catalog/rules/ids/ast-rule-ids.mts';
import { RULES_TOOL } from '../../../catalog/rules/rules-tool.mts';
import type { RuleHint } from '../hint-types.mts';

const TASK_HANDLE = /passed to (asyncio\.)?(create_task|ensure_future)\b/u;
const SHIELDED_WAIT = 'asyncio.wait_for(';
const RETURN_WHEN = /return_when=(\w+)/u;

function waitReturn(subject: string) {
  const first = RETURN_WHEN.exec(subject)?.[1];
  const finished = first === 'FIRST_EXCEPTION' ? 'a task raises' : 'the first task finishes';
  if (!subject.includes('timeout=')) {
    return `as soon as ${finished}`;
  }
  return first === undefined ? 'when its timeout passes' : `when its timeout passes or ${finished}`;
}

const SEPARATOR = ': ';

function parts(subject = '') {
  const index = subject.indexOf(SEPARATOR);
  return index === -1
    ? { scope: subject, call: '' }
    : { scope: subject.slice(0, index), call: subject.slice(index + SEPARATOR.length) };
}

const LOOP_GETTER = 'asyncio.get_event_loop';

function blockingDescribe(subject: string): string {
  if (subject === LOOP_GETTER) {
    return `\`${subject}\` inside a coroutine returns a loop that may not be the running one and warns or fails on newer Python versions`;
  }
  if (subject.includes(' calls ')) {
    return `\`${subject}\`, so this async function blocks the event loop and stalls every other task`;
  }
  return `\`${subject}\` runs in this async function and blocks the event loop while it waits for the database, a file or a lock, which stalls every other task`;
}

export const ASYNC_HINTS: readonly RuleHint[] = [
  {
    tool: RULES_TOOL,
    rules: [TASK_OUTLIVES_RESOURCE],
    describe: (subject) =>
      `\`${subject}\`: the resource closes when its \`with\` block ends, while the child task can still use it`,
    allowed: (subject = '') =>
      TASK_HANDLE.test(subject)
        ? 'Open the resource around the whole task group, or inside the child task, or await the task before the block ends.'
        : 'Open the resource around the whole task group, or inside the child task.',
  },
  {
    tool: RULES_TOOL,
    rules: [UNSHIELDED_CLEANUP_AWAIT],
    describe: (subject) =>
      `\`${subject}\` can be cancelled before the cleanup finishes, so the resource may stay open`,
    allowed:
      'Run the cleanup in a shielded scope with a deadline: `with trio.CancelScope(deadline=trio.current_time() + 5, shield=True): await resource.aclose()` (`anyio.CancelScope(deadline=anyio.current_time() + 5, shield=True)` in AnyIO; `move_on_after(5, shield=True)` needs Trio 0.27 or later). A shield without a deadline can hang shutdown.',
  },
  {
    tool: RULES_TOOL,
    rules: [TIMEOUT_ABANDONS_OPERATION],
    describe: (subject) =>
      subject.startsWith(SHIELDED_WAIT)
        ? `\`${subject}\` gives up after the timeout, but the shield keeps the task running and nothing cancels or awaits it afterwards`
        : `\`${subject}\` returns ${waitReturn(subject)}, but the tasks still pending keep running: nothing cancels, awaits or hands them on`,
    allowed: (subject = '') =>
      subject.startsWith(SHIELDED_WAIT)
        ? 'Cancel or await the task in the timeout path (`except asyncio.TimeoutError: task.cancel(); raise`), or drop the shield so `asyncio.wait_for` (or `async with asyncio.timeout(seconds):`) cancels the work on timeout.'
        : 'Cancel what is still pending (`for task in pending: task.cancel()`, then `await asyncio.gather(*pending, return_exceptions=True)`) or hand the set to an owner that does; or bound the work with `asyncio.wait_for(task, timeout)`, `async with asyncio.timeout(seconds):` or a `TaskGroup`, which cancel it.',
  },
  {
    tool: RULES_TOOL,
    rules: [LOCK_ORDER_INVERSION],
    describe: (subject) =>
      `${subject}: two threads or tasks that run both can each hold one lock and wait forever for the other, a deadlock that no test reliably shows`,
    allowed:
      'Take nested locks in one order everywhere in the class (if any path takes `self.a` and then `self.b`, no path takes `self.b` and then `self.a`), or guard the state with one lock. Only locks held in attributes of the class or the module (`self.lock`, `Registry.LOCK`) are compared, when they are built there from `threading.Lock`, `threading.RLock`, `threading.Condition`, a one-slot `threading.Semaphore` or an `asyncio`, AnyIO or Trio lock, or are named like a lock where the build is out of sight; a lock passed in, held in a local or taken in a called method is not followed.',
  },
  {
    tool: RULES_TOOL,
    rules: [INCONSISTENT_ATTRIBUTE_LOCKING],
    describe: (subject) =>
      `${subject}: a thread or task that writes here races with the locked writer, so an update is lost or another reader sees a stale value`,
    allowed:
      'Hold the same lock for every write of the attribute (`with self.lock:` or `async with self.lock:`), or keep the state where only the lock holder changes it (a method that takes the lock and returns the new value). `__init__`, `__new__`, `__post_init__`, a write in a nested function or lambda, a method the class calls while it holds a lock, a decorated method and a method that calls `acquire()` are not reported.',
  },
  {
    tool: RULES_TOOL,
    rules: [SUBPROCESS_WITHOUT_TIMEOUT],
    describe: (subject) =>
      `\`${subject}\` waits for a child process without a deadline, so a command that never exits hangs this code for good`,
    allowed:
      'Pass a timeout: `subprocess.run(args, timeout=30, check=True)`, `process.communicate(timeout=30)` or `process.wait(timeout=30)` (then kill the child on `TimeoutExpired`). Wrap an asyncio wait in `async with asyncio.timeout(30):` or `asyncio.wait_for(process.wait(), 30)`. A program whose purpose is to run the child to completion, such as a build wrapper, takes an exception.',
  },
  {
    tool: RULES_TOOL,
    rules: [BLOCKING_HELPER_IN_ASYNC],
    describe: blockingDescribe,
    allowed:
      'Run the blocking work in a worker thread: `await asyncio.to_thread(fetch_profile, url)`, `await loop.run_in_executor(None, fetch_profile, url)` or, for Django ORM code, `await sync_to_async(load_credits)(team_id)` or the async methods (`await Model.objects.aget(...)`, `acount`, `acreate`, `async for`); use `asyncio.get_running_loop()` instead of `get_event_loop()`, and an async client (`httpx.AsyncClient`, `aiohttp`) with `await asyncio.sleep(...)`. Work done at startup, before the loop serves requests, takes an exception.',
  },
  {
    tool: RULES_TOOL,
    rules: [UNBOUNDED_WAIT],
    describe: (subject) =>
      `\`${subject}\` waits without a timeout, so a task that never finishes hangs this thread for good`,
    allowed:
      'Pass a timeout in seconds: `future.result(timeout=30)`, `concurrent.futures.wait(futures, timeout=30)`, `thread.join(timeout=30)` (then check `is_alive()`). A program whose purpose is to wait for the work to finish, such as a shutdown that joins the worker it just told to stop, takes an exception.',
  },
  {
    tool: RULES_TOOL,
    rules: [TIMEOUT_SCOPE_PATH_WITHOUT_CHECKPOINT],
    describe: (subject: string): string => {
      const { scope, call } = parts(subject);
      return `\`${scope}\` has a path that runs \`${call}\` without reaching a checkpoint (an \`await\` that suspends, \`async with\` or \`async for\`), so its timeout or cancellation cannot interrupt that path`;
    },
    allowed:
      'Reach a checkpoint on every path through the scope: await the slow work (`await asyncio.to_thread(work)`, `await trio.to_thread.run_sync(work)`, `await anyio.to_thread.run_sync(work)`), or add an explicit checkpoint before it (`await asyncio.sleep(0)`, `await trio.lowlevel.checkpoint()`, `await anyio.lowlevel.checkpoint()`), or move the checkpoint-free path out of the scope. A scope with no checkpoint at all is reported by Ruff ASYNC100.',
  },
  {
    tool: RULES_TOOL,
    rules: [FUTURE_WITHOUT_EXCEPTION],
    describe: (subject) =>
      `\`${subject}\` is completed only by \`set_result\` from a callback, so when the work behind the callback fails the future never completes and whoever awaits it waits forever`,
    allowed:
      'Give the callback a failure path that calls `set_exception` (`register(reply.set_result, reply.set_exception)`, or `except Exception as error: reply.set_exception(error)` around the work), or await a coroutine API that raises by itself, such as `loop.run_in_executor(...)` or `asyncio.to_thread(...)`.',
  },
];
