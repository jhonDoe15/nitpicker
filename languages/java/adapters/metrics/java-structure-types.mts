export type CodeKind = 'source' | 'test';

export type CodeEntry = {
  readonly path: string;
  readonly packagePath: string;
  readonly kind: CodeKind;
};

export type ProjectManifest = {
  readonly sourceRoots?: readonly string[] | undefined;
  readonly testSourceRoots?: readonly string[] | undefined;
  readonly kotlinSourceRoots?: readonly string[] | undefined;
  readonly kotlinTestSourceRoots?: readonly string[] | undefined;
};

export type MethodEntry = {
  readonly file: string;
  readonly start: number;
  readonly end: number;
  readonly [field: string]: unknown;
};

type FilePolicy = {
  readonly exclude?: readonly string[] | undefined;
  readonly baselineRoot?: string | undefined;
  readonly thresholds?: Readonly<Record<string, number>> | undefined;
  readonly exceptions?: readonly unknown[] | undefined;
  readonly conventions?: unknown;
};

export type FileLimitOptions = {
  readonly manifest: ProjectManifest;
  readonly kotlin: boolean;
  readonly policy?: FilePolicy;
};
