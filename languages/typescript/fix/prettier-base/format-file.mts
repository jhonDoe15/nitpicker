import path from 'node:path';
import { stripVTControlCharacters } from 'node:util';
import type * as prettier from 'prettier';
import { ignoreOptions, lacksLocation } from './prettier-runner-types.mts';
import {
  isIgnoredByLayers,
  layeredPrettierOptions,
} from '../../adapters/prettier/prettier-layers.mts';
import type { Input, Layers, SourceFile } from './prettier-runner-types.mts';

type Formatted = {
  readonly path: string;
  readonly ignored?: true;
  readonly formatted?: string;
  readonly error?: string;
  readonly unparsable?: true;
};

type Run = { readonly input: Input; readonly layers: Layers };

async function isIgnored(formatter: typeof prettier, { input, layers }: Run, relativePath: string) {
  if (input.layered) {
    return isIgnoredByLayers(formatter, { ...layers, relativePath });
  }
  const info = await formatter.getFileInfo(
    path.join(input.projectRoot, relativePath),
    ignoreOptions(layers),
  );
  return info.ignored || info.inferredParser === null;
}

function optionsFor(formatter: typeof prettier, { input, layers }: Run, relativePath: string) {
  return input.layered
    ? layeredPrettierOptions(formatter, { ...layers, relativePath })
    : layers.policyOptions;
}

function messageOf(error: unknown) {
  return stripVTControlCharacters(error instanceof Error ? error.message : String(error));
}

export async function formatOne(
  formatter: typeof prettier,
  run: Run,
  { path: relativePath, filePath, source }: SourceFile,
): Promise<Formatted> {
  try {
    if (await isIgnored(formatter, run, relativePath)) {
      return { path: relativePath, ignored: true };
    }
    const options = await optionsFor(formatter, run, relativePath);
    return {
      path: relativePath,
      formatted: await formatter.format(source, { ...options, filepath: filePath }),
    };
  } catch (error) {
    return lacksLocation(error)
      ? { path: relativePath, error: messageOf(error) }
      : { path: relativePath, unparsable: true };
  }
}
