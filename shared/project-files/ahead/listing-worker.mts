import { setImmediate as nextTurn } from 'node:timers/promises';
import { serveBridge } from '../../processes/workers/worker-service.mts';
import { treeForRun } from '../project-files.mts';

type Listed = ReturnType<typeof treeForRun>;

const started = new Map<string, Listed>();

function listedOnce(top: string): Listed {
  const listed = started.get(top) ?? treeForRun(top);
  started.set(top, listed);
  return listed;
}

serveBridge({
  answer: async ({ top, stored }: { readonly top: string; readonly stored: boolean }) => {
    const { tree, store } = await listedOnce(top);
    if (!stored) {
      return { tree };
    }
    await nextTurn();
    store();
    return {};
  },
  errors: { write: () => undefined },
});
