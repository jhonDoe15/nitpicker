import { pathToFileURL } from 'node:url';
import { resolveTool } from '../../../../../core/tooling/tool-resolution.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';

export type LoaderEntry = {
  module: string;
  load: (loader: unknown, file: string) => Promise<unknown>;
};

type ToolFunction = (...args: unknown[]) => unknown;

function isFunction(value: unknown): value is ToolFunction {
  return typeof value === 'function';
}

export async function importToolFile(tool: string, bin: string): Promise<unknown> {
  const { binPath } = resolveTool(tool, { bin });
  const loaded: unknown = await import(pathToFileURL(binPath).href);
  return loaded;
}

export function toolFunction(loaded: unknown, name: string): ToolFunction {
  const found = fieldOf(loaded, name);
  if (!isFunction(found)) {
    throw new TypeError(`The tool module does not export ${name}`);
  }
  return found;
}

export function loadResolvedConfigFile(loader: unknown, file: string): unknown {
  return toolFunction(loader, 'loadResolvedConfigFile')(file, {});
}
