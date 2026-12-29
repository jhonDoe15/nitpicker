import { fileURLToPath } from 'node:url';
import { whenInvoked } from '../../../shared/entry/when-invoked.mjs';
import { prepareEngine } from '../build-engine.mts';

whenInvoked(import.meta.url, () => {
  const root = fileURLToPath(new URL('../../../', import.meta.url));
  const binary = prepareEngine(root);
  process.stdout.write(`Engine ready: ${String(binary)}\n`);
});
