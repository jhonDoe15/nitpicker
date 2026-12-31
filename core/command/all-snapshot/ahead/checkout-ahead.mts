import { spawn, type ChildProcess } from 'node:child_process';
import { existsSync, realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { isStrictlyInside } from '../../../../shared/filesystem.mts';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';
import { fieldOf, optionalText, parseJson, textOf } from '../../../../shared/values/readers.mts';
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
};

type Ahead = {
  readonly stamp: ReturnType<typeof runStamp>;
  readonly captured: CapturedSnapshot;
  readonly worktree: Worktree;
};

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
  if (worktreeRoot === undefined) {
    return undefined;
  }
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
    worktree: held.worktreeAt(worktreeRoot),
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
}: AheadRequest): HeldCheckout | undefined {
  const repository = attempt(() =>
    realpathSync(runGit(projectRoot, ['rev-parse', '--show-toplevel']).trim()),
  );
  return repository.ok && !wouldBeCaptured(repository.value, outputRoot)
    ? holdHeadCheckout(repository.value, environment)
    : undefined;
}

export function startCheckoutAhead(ahead: AheadRequest): CheckoutAhead | undefined {
  const held = heldCheckout(ahead);
  if (held === undefined) {
    return undefined;
  }
  const { projectRoot, outputRoot } = ahead;
  const { temporaryRoot, worktreeRoot } = held.lease;
  const request = JSON.stringify({ projectRoot, outputRoot, temporaryRoot, worktreeRoot });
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
      const ahead = text === undefined ? undefined : aheadOf(text, held);
      if (ahead === undefined) {
        held.release();
      }
      return ahead;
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
