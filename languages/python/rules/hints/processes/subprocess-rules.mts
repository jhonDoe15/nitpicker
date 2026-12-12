import {
  GROWING_PROCESS_ARGUMENTS,
  UNGUARDED_OPTION_LIST,
  JVM_HEAP_WITHOUT_GOAL,
  STATUS_ONLY_SPAWN_CHECK,
  STDERR_AS_FAILURE,
  HEAD_CUT_ERROR_OUTPUT,
  WRAPPER_ONLY_TIMEOUT,
} from '../../../catalog/rules/ids/runtime-rule-ids.mts';
import { RULES_TOOL } from '../../../catalog/rules/rules-tool.mts';
import type { RuleHint } from '../hint-types.mts';

export const SUBPROCESS_RULE_HINTS: readonly RuleHint[] = [
  {
    tool: RULES_TOOL,
    rules: [GROWING_PROCESS_ARGUMENTS],
    describe: (subject) =>
      `\`${subject}\` passes a list that grows with the project (a file listing, glob result or path list) ` +
      `in child process arguments, which fails with \`E2BIG\` ("Argument list too long") on a large project`,
    allowed:
      'Pass the list another way: an argument file (`@args.txt`), standard input, a file-list option ' +
      '(`--files-from`), the `CLASSPATH` environment variable for a class path, or the list split into chunks.',
  },
  {
    tool: RULES_TOOL,
    rules: [UNGUARDED_OPTION_LIST],
    describe: (subject) =>
      `\`${subject}\` builds a process option from a filtered or listed sequence without checking whether it is empty, ` +
      `so an empty list passes an empty value or consumes the next flag`,
    allowed:
      'Check the list first (`if not dirs: return`) and skip the option or the run when it is empty.',
  },
  {
    tool: RULES_TOOL,
    rules: [JVM_HEAP_WITHOUT_GOAL],
    describe: (subject) =>
      `\`${subject}\` starts JVMs in a loop or pool with a heap ceiling (\`-Xmx\` or \`-XX:MaxRAMPercentage\`) ` +
      `and no heap goal, so each JVM grows toward its ceiling and the JVMs together hold far more than their live data`,
    allowed: 'Add `-XX:GCTimeRatio=4` (or `-XX:SoftMaxHeapSize` with ZGC) next to the ceiling.',
  },
  {
    tool: RULES_TOOL,
    rules: [STATUS_ONLY_SPAWN_CHECK],
    describe: (subject) =>
      `\`${subject}\` checks a subprocess exit status in a way that treats \`None\` (still running) or a negative ` +
      `signal exit code (such as \`-9\` from \`SIGKILL\`) as success or passes \`None\` to \`sys.exit\``,
    allowed:
      'Check `returncode is None` before using an unwaited `Popen` or `poll()` result, and compare with ' +
      '`returncode != 0` or `returncode == 0` (or pass `check=True`) so negative signal exits count as failures.',
  },
  {
    tool: RULES_TOOL,
    rules: [STDERR_AS_FAILURE],
    describe: (subject) =>
      `\`${subject}\` treats any text on standard error of a finished child process as a failure, ` +
      `even though standard error also carries warnings, notices and progress`,
    allowed:
      'Decide failure by the exit status (`result.returncode != 0` or `check=True`) and keep `result.stderr` ' +
      'for the error message.',
  },
  {
    tool: RULES_TOOL,
    rules: [HEAD_CUT_ERROR_OUTPUT],
    describe: (subject) =>
      `\`${subject}\` keeps only the start of tool output in an error, dropping the failing task, ` +
      `cause or summary printed at the end`,
    allowed:
      'Keep the end of the output (`stderr[-4000:]`), or keep both the start and the end with a marker between them.',
  },
  {
    tool: RULES_TOOL,
    rules: [WRAPPER_ONLY_TIMEOUT],
    describe: (subject) =>
      `This timed subprocess runs through ${subject}, so when the timeout fires only the wrapper dies ` +
      `and its child process keeps running in the background`,
    allowed:
      'Start the target executable directly without a wrapper, or start `Popen` with `start_new_session=True` ' +
      'and kill the whole process group on timeout (`os.killpg(proc.pid, signal.SIGKILL)` on POSIX, `taskkill /T /F` on Windows).',
  },
];
