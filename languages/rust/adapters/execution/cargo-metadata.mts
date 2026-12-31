import { run } from './cargo-process.mts';
import {
  isPlainObject,
  fieldOf,
  listOf,
  parseJson,
  textOf,
  textsOf,
} from '../../../../shared/values/readers.mts';
import type { CargoPackage, CargoTarget, CargoWorkspace, RustContext } from '../rust-types.mts';

const METADATA_RULE = 'cargo-metadata-failed';
const DEFAULT_EDITION = '2015';

function targetOf(value: unknown): CargoTarget {
  return {
    kinds: textsOf(fieldOf(value, 'kind')),
    srcPath: textOf(fieldOf(value, 'src_path')),
  };
}

function packageOf(value: unknown): CargoPackage {
  const edition = fieldOf(value, 'edition');
  const dependencies = fieldOf(value, 'dependencies');
  const features = fieldOf(value, 'features');
  return {
    ...(Array.isArray(dependencies) && dependencies.length === 0 && { dependencyFree: true }),
    name: textOf(fieldOf(value, 'name')),
    ...(Array.isArray(dependencies) && isPlainObject(features)
      ? { featureInputs: { dependencies, features } }
      : {}),
    manifestPath: textOf(fieldOf(value, 'manifest_path')),
    edition: typeof edition === 'string' && edition !== '' ? edition : DEFAULT_EDITION,
    targets: listOf(fieldOf(value, 'targets')).map(targetOf),
  };
}

function parseMetadata(text: string): CargoWorkspace {
  const metadata = parseJson(text);
  const members = new Set(textsOf(fieldOf(metadata, 'workspace_members')));
  return {
    workspaceRoot: textOf(fieldOf(metadata, 'workspace_root')),
    packages: listOf(fieldOf(metadata, 'packages'))
      .filter((entry) => members.size === 0 || members.has(textOf(fieldOf(entry, 'id'))))
      .map(packageOf),
  };
}

export function readWorkspace(context: RustContext): CargoWorkspace {
  const command = ['cargo', 'metadata', '--no-deps', '--format-version', '1'];
  return parseMetadata(run(context, command, { rule: METADATA_RULE }).stdout);
}
