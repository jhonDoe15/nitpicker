import { readFile } from 'node:fs/promises';
import { textOf } from '../../../shared/values/readers.mts';
import { parseManifest } from './run-supported-types.mts';
import type { Cli, Loaded, Stderr } from './run-supported-types.mts';
import { bunMessage, unloadableNodeMessage, unsupportedNodeMessage } from './node-version.mts';

async function loadCli(load: () => Promise<Cli>): Promise<Loaded> {
  try {
    return await load();
  } catch (error) {
    if (error instanceof SyntaxError) {
      return { loadError: error };
    }
    throw error;
  }
}

export async function runSupported(
  stderr: Stderr,
  load: () => Promise<Cli>,
  versions: Readonly<Partial<Record<string, string>>> = process.versions,
): Promise<unknown> {
  const manifest = parseManifest(
    await readFile(new URL('../../../package.json', import.meta.url), 'utf8'),
  );
  const nodeVersion = textOf(versions['node']);
  const unsupported =
    bunMessage(versions['bun'], manifest.engines.node) ??
    unsupportedNodeMessage(nodeVersion, manifest.engines.node);
  if (unsupported !== undefined) {
    stderr.write(`${unsupported}\n`);
    return 2;
  }
  const cli = await loadCli(load);
  if (cli.loadError !== undefined) {
    stderr.write(`${unloadableNodeMessage(nodeVersion, manifest.engines.node, cli.loadError)}\n`);
    return 2;
  }
  return cli.runCli();
}
