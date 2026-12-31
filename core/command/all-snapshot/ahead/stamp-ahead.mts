import { serveBridge } from '../../../../shared/processes/workers/worker-service.mts';
import { runStamp } from '../../../diff/reporting/run-stamp/run-stamp.mts';

serveBridge({
  answer: ({
    projectRoot,
    outputRoot,
  }: Omit<Parameters<typeof runStamp>[0], 'now' | 'sharedHead'>) =>
    Promise.resolve(runStamp({ projectRoot, outputRoot })),
  errors: { write: () => undefined },
});
