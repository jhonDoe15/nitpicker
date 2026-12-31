import { startChecksSession } from '../../../../../shared/engine/checks-session/checks-session.mts';
import { startTypedServer } from '../../../../../shared/engine/typed-server/typed-server.mts';
import { PROJECT_CORES_ENVIRONMENT } from '../../../../../shared/processes/machine-capacity.mts';
import type { RunContext } from '../project-rows.mts';
import { startRunHosts } from './run-hosts.mts';

type Broker = Awaited<
  ReturnType<typeof import('../../../../diff/execution/memory/memory-broker.mts').startMemoryBroker>
>;

export type RunServices = {
  readonly environment: Readonly<Record<string, string>>;
  readonly close: () => Promise<void>;
};

type Needs = {
  readonly context: RunContext;
  readonly broker: Broker;
  readonly workers: number;
  readonly checks: NonNullable<Parameters<typeof startRunHosts>[1]>['checks'];
};

export async function startRunServices({
  context,
  broker,
  workers,
  checks,
}: Needs): Promise<RunServices> {
  const { environment, options } = context.cli;
  const typedServer = await startTypedServer(environment, { memory: broker.resident });
  const hosted = { memory: broker.idle, workers, ...(checks === undefined ? {} : { checks }) };
  const runHosts = await startRunHosts(environment, hosted);
  const session = startChecksSession(
    { ...environment, ...PROJECT_CORES_ENVIRONMENT },
    { fix: options.fix },
  );
  return {
    environment: {
      ...PROJECT_CORES_ENVIRONMENT,
      ...session.environment,
      ...typedServer.environment,
      ...runHosts.environment,
    },
    close: async () => {
      try {
        await runHosts.close();
      } finally {
        session.close();
        await typedServer.close();
      }
    },
  };
}
