import { listTreeForRun } from '../../../../shared/project-files/project-files.mts';
import { captureWorkingTree } from '../../../diff/git/repository/git.mts';
import {
  canonicalPath,
  prepareLeasedWorktree,
} from '../../../diff/git/head-checkout/prepared-checkout.mts';
import { addMemoryWorktree } from '../../../diff/git/head-checkout/memory/memory-checkout.mts';
import {
  heldMegabytes,
  sizeRefusal,
  treeSize,
} from '../../../diff/git/head-checkout/memory/memory-room.mts';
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
const repositoryRoot = canonicalPath(captured.repositoryRoot);
const commitSha = textOf(captured.capturedSha);
const folders = {
  temporaryRoot: textOf(fieldOf(request, 'temporaryRoot')),
  worktreeRoot: textOf(fieldOf(request, 'worktreeRoot')),
};

type Checkout = {
  readonly worktreeRoot?: string;
  readonly heldMegabytes?: number;
  readonly onDisk?: string;
};

function checkoutInMemory(): Checkout {
  const size = treeSize(repositoryRoot, commitSha);
  const onDisk = sizeRefusal(size);
  return onDisk === undefined
    ? {
        worktreeRoot: addMemoryWorktree(repositoryRoot, folders.worktreeRoot, commitSha),
        heldMegabytes: heldMegabytes(size),
      }
    : { onDisk };
}

const checkout: Checkout =
  fieldOf(request, 'inMemory') === true
    ? checkoutInMemory()
    : { worktreeRoot: prepareLeasedWorktree(repositoryRoot, folders, commitSha) };
if (checkout.worktreeRoot !== undefined) {
  await listTreeForRun(checkout.worktreeRoot);
}
const stamped = settleStamp();
stamping.stop();
if (stamped.kind !== 'answer') {
  throw new Error(`the stamp of the working tree was not made: ${stamped.kind}`);
}
process.stdout.write(JSON.stringify({ stamp: stamped.reply, captured, ...checkout }));
