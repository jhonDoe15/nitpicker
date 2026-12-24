import type TypeScript from 'typescript';
import type { NativeDiagnostic } from '../native-api.mts';

const ORIGINATES_AT_NAMESPACE_IMPORT = 7038;

type Diagnostics = readonly TypeScript.Diagnostic[];

function namesNamespaceImport({
  code,
  relatedInformation = [],
  messageChain = [],
}: NativeDiagnostic): boolean {
  return (
    code === ORIGINATES_AT_NAMESPACE_IMPORT ||
    relatedInformation.some(namesNamespaceImport) ||
    messageChain.some(namesNamespaceImport)
  );
}

export function filesCallingNamespaces(diagnostics: readonly NativeDiagnostic[]): {
  readonly callingFiles?: ReadonlySet<string>;
} {
  const callingFiles = new Set(
    diagnostics.flatMap((diagnostic) =>
      diagnostic.fileName !== undefined && namesNamespaceImport(diagnostic)
        ? [diagnostic.fileName]
        : [],
    ),
  );
  return callingFiles.size === 0 ? {} : { callingFiles };
}

function placeOf({ file, start }: TypeScript.Diagnostic): string {
  return `${String(start)}:${file?.fileName ?? ''}`;
}

export function settledByOwnCompiler(
  native: Diagnostics,
  own: Diagnostics,
  callingFiles: ReadonlySet<string>,
): Diagnostics {
  function isCalling({ file }: TypeScript.Diagnostic): boolean {
    return file !== undefined && callingFiles.has(file.fileName);
  }
  const ownPlaces = new Set(own.map(placeOf));
  return [
    ...native.filter(
      (diagnostic) =>
        diagnostic.file === undefined ||
        (!isCalling(diagnostic) && ownPlaces.has(placeOf(diagnostic))),
    ),
    ...own.filter(isCalling),
  ];
}
