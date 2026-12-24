import path from 'node:path';
import type * as prettier from 'prettier';
import {
  ignoreOptions,
  isIgnoredByLayers,
  layeredPrettierOptions,
  lacksLocation,
} from './prettier-runner-types.mts';
import type { Input, Layers, SourceFile } from './prettier-runner-types.mts';

type Formatted = {
  readonly path: string;
  readonly ignored?: true;
  readonly formatted?: string;
  readonly error?: string;
  readonly unparsable?: true;
};

async function isIgnored(
  formatter: typeof prettier,
  input: Input,
  layers: Layers,
  relativePath: string,
) {
  if (input.layered) {
    return isIgnoredByLayers(formatter, { ...layers, relativePath });
  }
  const info = await formatter.getFileInfo(
    path.join(input.projectRoot, relativePath),
    ignoreOptions(layers),
  );
  return info.ignored || info.inferredParser === null;
}

function optionsFor(
  formatter: typeof prettier,
  input: Input,
  layers: Layers,
  relativePath: string,
) {
  return input.layered
    ? layeredPrettierOptions(formatter, { ...layers, relativePath })
    : layers.policyOptions;
}

function messageOf(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}

export async function formatOne(
  formatter: typeof prettier,
  { input, layers }: { readonly input: Input; readonly layers: Layers },
  { path: relativePath, filePath, source }: SourceFile,
): Promise<Formatted> {
  try {
    if (await isIgnored(formatter, input, layers, relativePath)) {
      return { path: relativePath, ignored: true };
    }
    const options = await optionsFor(formatter, input, layers, relativePath);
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
