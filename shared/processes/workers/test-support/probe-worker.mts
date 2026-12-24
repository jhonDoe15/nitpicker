import { serveBridge } from '../worker-service.mts';

type Probe = { readonly mode: string; readonly variable?: string };

function counted(): (probe: Probe) => Promise<object> {
  let count = 0;
  return async ({ mode, variable = '' }) => {
    if (mode === 'silent') {
      await new Promise(() => undefined);
    }
    if (mode === 'fail') {
      throw new Error('probe failure');
    }
    if (mode === 'exit') {
      process.exit(1);
    }
    count += 1;
    return { count, value: process.env[variable] ?? 'unset' };
  };
}

serveBridge({ answer: counted(), errors: process.stderr });
