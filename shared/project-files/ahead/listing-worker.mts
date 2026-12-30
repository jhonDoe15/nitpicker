import { serveBridge } from '../../processes/workers/worker-service.mts';
import { listTreeForRun } from '../project-files.mts';

serveBridge({
  answer: async ({ top }: { readonly top: string }) => {
    await listTreeForRun(top);
    return {};
  },
  errors: { write: () => undefined },
});
