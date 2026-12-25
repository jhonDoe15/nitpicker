import { rule as ioInLoop } from '../no-io-in-loop.mts';
import { loopCases } from '../../../test-support/queries/loop-cases.mts';

const { tester, silent, reported } = loopCases('stop-checks');

tester.run('no-io-in-loop reads a stop check in the body of a worker loop', ioInLoop, {
  valid: [
    silent(
      'the abort check returns',
      'while (true) { if (signal.aborted) return; await claimNext(db); }',
    ),
    silent(
      'the stop flag breaks a for loop without a test',
      'let stopped = false; for (;;) { if (stopped) { break; } const task = await claimNext(db); stopped = !task; }',
    ),
    silent(
      'the abort check throws',
      "while (true) { if (signal.aborted) throw new Error('stopped'); await claimNext(db); }",
    ),
    silent(
      'a converted field of the claimed task',
      "while (!signal.aborted) { const task = await claimNext(db); const id = String(task.id); await db('tasks').where({ id }).del(); }",
    ),
    silent(
      'the text of the claimed task id',
      "while (!signal.aborted) { const task = await claimNext(db); const id = task.id.toString(); await db('tasks').where({ id }).del(); }",
    ),
  ],
  invalid: [
    reported(
      'the text of a generator may differ on every pass',
      "declare const gen: any; while (true) { if (signal.aborted) return; const id = gen.toString(); await db('t').where({ id }); }",
    ),
    reported(
      'a stop check with an else branch',
      "while (true) { if (signal.aborted) { return; } else { use(1); } await db('users').where({ active: true }).del(); }",
    ),
    reported(
      'the check only skips a pass',
      "while (true) { if (signal.aborted) continue; await db('users').where({ active: true }).del(); }",
    ),
    reported(
      'the check is not of a stop flag',
      "while (true) { if (ids.length === 0) return; await db('users').where({ active: true }).del(); ids.length -= 1; }",
    ),
    reported(
      'a stop check does not hide a query for an item taken from a list',
      "while (true) { if (signal.aborted) return; const id = ids.pop(); await db('users').where({ id }).del(); }",
    ),
    reported(
      'a converted counter',
      "let next = 0; while (!signal.aborted) { const id = String(next++); await db('tasks').where({ id }).del(); }",
    ),
  ],
});
