import type TypeScript from 'typescript';
import type {
  DiagnosticRequest,
  NativeDiagnostic,
  NativeProgram,
  ReportsFile,
} from '../native-api.mts';

type PerFileMethod =
  | 'getSyntacticDiagnostics'
  | 'getBindDiagnostics'
  | 'getSemanticDiagnostics'
  | 'getDeclarationDiagnostics';

function perFile(
  program: NativeProgram,
  method: PerFileMethod,
  files: readonly string[] | undefined,
): DiagnosticRequest {
  if (files === undefined) {
    return () => program[method]();
  }
  return () => (files.length === 0 ? [] : listedDiagnostics(program, method, files));
}

async function listedDiagnostics(
  program: NativeProgram,
  method: PerFileMethod,
  files: readonly string[],
): Promise<readonly NativeDiagnostic[]> {
  try {
    return await program[method](files);
  } catch {
    return program[method]();
  }
}

export async function reportedFileNames(
  program: NativeProgram,
  reportsFile: ReportsFile | undefined,
): Promise<readonly string[] | undefined> {
  if (reportsFile === undefined) {
    return undefined;
  }
  return (await program.getSourceFileNames()).filter((fileName) => reportsFile(fileName));
}

export type CheckedRequests = {
  readonly files: readonly string[] | undefined;
  readonly emitsDeclarations: boolean;
  readonly asksGlobals: boolean;
};

export function checkedRequests(
  program: NativeProgram,
  { files, emitsDeclarations, asksGlobals }: CheckedRequests,
): readonly DiagnosticRequest[] {
  return [
    perFile(program, 'getSyntacticDiagnostics', files),
    ...(asksGlobals ? [() => program.getGlobalDiagnostics()] : []),
    perFile(program, 'getBindDiagnostics', files),
    perFile(program, 'getSemanticDiagnostics', files),
    ...(emitsDeclarations ? [perFile(program, 'getDeclarationDiagnostics', files)] : []),
  ];
}

export function reportedPreEmitDiagnostics(
  ts: typeof TypeScript,
  program: TypeScript.Program,
  reportsFile: ReportsFile | undefined,
): readonly TypeScript.Diagnostic[] {
  if (reportsFile === undefined) {
    return ts.getPreEmitDiagnostics(program);
  }
  const files = program.getSourceFiles().filter(({ fileName }) => reportsFile(fileName));
  const options = program.getCompilerOptions();
  const declarations = options.declaration === true || options.composite === true;
  return ts.sortAndDeduplicateDiagnostics([
    ...program.getConfigFileParsingDiagnostics(),
    ...program.getOptionsDiagnostics(),
    ...files.flatMap((file) => program.getSyntacticDiagnostics(file)),
    ...program.getGlobalDiagnostics(),
    ...files.flatMap((file) => program.getSemanticDiagnostics(file)),
    ...(declarations ? files.flatMap((file) => program.getDeclarationDiagnostics(file)) : []),
  ]);
}
