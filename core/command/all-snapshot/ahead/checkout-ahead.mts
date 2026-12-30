import { spawn, type ChildProcess } from 'node:child_process';
import { existsSync, realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { isStrictlyInside } from '../../../../shared/filesystem.mts';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';
import {
  fieldOf,
  numberOr,
  optionalText,
  parseJson,
  textOf,
} from '../../../../shared/values/readers.mts';
import { reducedRunMemory } from '../../../../shared/processes/memory/available-memory.mts';
import type { Trace } from '../../../../shared/engine/engine-rows.mts';
import {
  holdMemoryCheckout,
  removeAbandonedCheckouts,
} from '../../../diff/git/head-checkout/memory/memory-checkout.mts';
import { hostRefusal } from '../../../diff/git/head-checkout/memory/memory-room.mts';
import {
  type HeldCheckout,
  holdHeadCheckout,
} from '../../../diff/git/head-checkout/reusable-checkout.mts';
import { runGit } from '../../../diff/git/repository/command.mts';
import type { Worktree } from '../../../diff/git/repository/worktree.mts';
import type { runStamp } from '../../../diff/reporting/run-stamp/run-stamp.mts';
import type { CapturedSnapshot } from './captured-snapshot.mts';

type AheadRequest = {
  readonly projectRoot: string;
  readonly outputRoot: string;
  readonly environment: NodeJS.ProcessEnv;
  /** Why the run wants its checkout on disk; without a reason it goes into memory where it fits. */
  readonly onDisk?: string | undefined;
  readonly trace?: Trace | undefined;
};

type Ahead = {
  readonly stamp: ReturnType<typeof runStamp>;
  readonly captured: CapturedSnapshot;
  /** Missing when the checkout did not fit in memory. */
  readonly worktree: Worktree | undefined;
};

type Place = { readonly held: HeldCheckout; readonly onDisk: string | undefined };

export type CheckoutAhead = {
  readonly take: () => Promise<Ahead | undefined>;
  readonly cancel: () => Promise<void>;
};

const PREPARE = fileURLToPath(checkoutModuleUrl(new URL('./prepare-ahead.mjs', import.meta.url)));
const OWN_GROUP = process.platform !== 'win32';

function finished(child: ChildProcess): Promise<string | undefined> {
  const written: Buffer[] = [];
  child.stdout?.on('data', (chunk: Buffer) => written.push(chunk));
  return new Promise((resolve) => {
    child.on('error', () => {
      resolve(undefined);
    });
    child.on('close', (code) => {
      resolve(code === 0 ? Buffer.concat(written).toString('utf8') : undefined);
    });
  });
}

function stop(child: ChildProcess): void {
  const { pid } = child;
  if (pid === undefined || child.exitCode !== null || child.signalCode !== null) {
    return;
  }
  attempt(() => (OWN_GROUP ? process.kill(-pid, 'SIGKILL') : child.kill('SIGKILL')));
}

function aheadOf(text: string, held: HeldCheckout): Ahead | undefined {
  const value = parseJson(text);
  const stamp = fieldOf(value, 'stamp');
  const captured = fieldOf(value, 'captured');
  const worktreeRoot = optionalText(fieldOf(value, 'worktreeRoot'));
  const workingTree = optionalText(fieldOf(stamp, 'workingTree'));
  return {
    stamp: {
      generatedAt: textOf(fieldOf(stamp, 'generatedAt')),
      ...(workingTree === undefined ? {} : { workingTree }),
    },
    captured: {
      repositoryRoot: textOf(fieldOf(captured, 'repositoryRoot')),
      relativeProjectPath: textOf(fieldOf(captured, 'relativeProjectPath')),
      capturedSha: fieldOf(captured, 'capturedSha'),
    },
    worktree: worktreeRoot === undefined ? undefined : held.worktreeAt(worktreeRoot),
  };
}

function wouldBeCaptured(repositoryRoot: string, folder: string): boolean {
  return (
    existsSync(folder) &&
    isStrictlyInside(repositoryRoot, realpathSync(folder)) &&
    !attempt(() => runGit(repositoryRoot, ['check-ignore', '--quiet', folder])).ok
  );
}

function heldCheckout({
  projectRoot,
  outputRoot,
  environment,
  onDisk = hostRefusal(),
}: AheadRequest): Place | undefined {
  const repository = attempt(() =>
    realpathSync(runGit(projectRoot, ['rev-parse', '--show-toplevel']).trim()),
  );
  if (!repository.ok || wouldBeCaptured(repository.value, outputRoot)) {
    return undefined;
  }
  removeAbandonedCheckouts(repository.value);
  const inMemory = onDisk === undefined ? holdMemoryCheckout(repository.value) : undefined;
  if (inMemory !== undefined) {
    return { held: inMemory, onDisk: undefined };
  }
  const held = holdHeadCheckout(repository.value, environment);
  return held && { held, onDisk: onDisk ?? 'no folder could be made in memory' };
}

function placed(text: string | undefined, { held, onDisk }: Place, ahead: AheadRequest): void {
  const answer = text === undefined ? undefined : parseJson(text);
  const megabytes = numberOr(fieldOf(answer, 'heldMegabytes'), 0);
  if (megabytes > 0) {
    Object.assign(ahead.environment, reducedRunMemory(ahead.environment, megabytes));
    ahead.trace?.(`head checkout in memory: ${held.lease.worktreeRoot}, ${String(megabytes)} MB`);
    return;
  }
  const reason = onDisk ?? optionalText(fieldOf(answer, 'onDisk')) ?? 'the one in memory failed';
  ahead.trace?.(`head checkout on disk: ${reason}`);
}

export function startCheckoutAhead(ahead: AheadRequest): CheckoutAhead | undefined {
  const place = heldCheckout(ahead);
  if (place === undefined) {
    return undefined;
  }
  const { held } = place;
  const { projectRoot, outputRoot } = ahead;
  const { temporaryRoot, worktreeRoot } = held.lease;
  const request = JSON.stringify({
    projectRoot,
    outputRoot,
    temporaryRoot,
    worktreeRoot,
    inMemory: place.onDisk === undefined,
  });
  const child = spawn(process.execPath, [PREPARE, request], {
    detached: OWN_GROUP,
    stdio: ['ignore', 'pipe', 'ignore'],
    windowsHide: true,
  });
  held.whenStopped(() => {
    stop(child);
  });
  const written = finished(child);
  let isOver = false;
  return {
    take: async () => {
      const text = await written;
      isOver = true;
      placed(text, place, ahead);
      const taken = text === undefined ? undefined : aheadOf(text, held);
      if (taken?.worktree === undefined) {
        held.release();
      }
      return taken;
    },
    cancel: async () => {
      if (isOver) {
        return;
      }
      isOver = true;
      stop(child);
      await written;
      held.release();
    },
  };
}
