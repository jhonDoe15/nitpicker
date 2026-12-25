import { readManifest as untypedReadManifest } from '../scope-support.mts';

type Manifest = {
  readonly dependencies?: Readonly<Record<string, string>>;
  readonly peerDependencies?: Readonly<Record<string, string>>;
};

export const readManifest: (projectRoot: string) => Manifest | undefined = untypedReadManifest;
