import { listTreeForRun } from '../../../../shared/project-files/project-files.mts';
import { captureWorkingTree } from '../../../diff/git/repository/git.mts';
import {
  canonicalPath,
  prepareLeasedWorktree,
} from '../../../diff/git/head-checkout/prepared-checkout.mts';
import { fieldOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { GIT_TIMEOUT_MS } from '../../../../shared/processes/deadlines.mts';
import { workerBridge } from '../../../../shared/processes/workers/worker-bridge.mts';
import { captureSnapshot } from './captured-snapshot.mts';

const request = parseJson(textOf(process.argv[2]));
const projectRoot = textOf(fieldOf(request, 'projectRoot'));
const stamping = workerBridge(checkoutModuleUrl(new URL('./stamp-ahead.mjs', import.meta.url)));
const settleStamp = stamping.begin(
  { projectRoot, outputRoot: textOf(fieldOf(request, 'outputRoot')) },
  GIT_TIMEOUT_MS,
);
const captured = captureSnapshot(projectRoot, captureWorkingTree);
const worktreeRoot = prepareLeasedWorktree(
  canonicalPath(captured.repositoryRoot),
  {
    temporaryRoot: textOf(fieldOf(request, 'temporaryRoot')),
    worktreeRoot: textOf(fieldOf(request, 'worktreeRoot')),
  },
  textOf(captured.capturedSha),
);
await listTreeForRun(worktreeRoot);
const stamped = settleStamp();
stamping.stop();
if (stamped.kind !== 'answer') {
  throw new Error(`the stamp of the working tree was not made: ${stamped.kind}`);
}
process.stdout.write(JSON.stringify({ stamp: stamped.reply, captured, worktreeRoot }));
