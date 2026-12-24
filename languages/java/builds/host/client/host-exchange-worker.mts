import { serveBridge } from '../../../../../shared/processes/workers/worker-service.mts';
import { messageOf } from '../../../../../shared/values/readers.mts';
import { exchange, type Job, type Outcome } from './host-connect.mts';

export type ExchangeJob = Omit<Job, 'endsAt'>;

async function outcomeOf(job: ExchangeJob): Promise<Outcome> {
  try {
    return await exchange({ ...job, endsAt: Date.now() + job.timeoutMs });
  } catch (error) {
    return { kind: 'unavailable', reason: messageOf(error) };
  }
}

serveBridge({
  answer: async ({ job }: { readonly job: ExchangeJob }) => ({ outcome: await outcomeOf(job) }),
  errors: process.stderr,
});
