import { fileURLToPath } from 'node:url';
import { whenInvoked } from '../../../shared/entry/when-invoked.mjs';
import { prepareEngine } from '../build-engine.mts';

export function buildEngine(
  environment: NodeJS.ProcessEnv,
  write: (text: string) => void,
  prepare: typeof prepareEngine = prepareEngine,
): void {
  const root = fileURLToPath(new URL('../../../', import.meta.url));
  const binary = prepare(root, { mode: 'build', environment });
  write(`Engine ready: ${String(binary)}\n`);
}

whenInvoked(import.meta.url, () => {
  buildEngine(process.env, (text) => process.stdout.write(text));
});
