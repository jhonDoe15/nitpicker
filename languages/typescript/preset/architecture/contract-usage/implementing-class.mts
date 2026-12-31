import type TypeScript from 'typescript';
import { chainEnd } from '../../../../../shared/traversal.mts';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';

const ts = typescriptApi();

type ReadModule = {
  readonly fileName: string;
  readonly text: string;
  readonly options: TypeScript.CompilerOptions;
};

const CLASS = /\bclass\b/u;
const IMPLEMENTS = /\bimplements\b/u;
const INSTALLED_DECLARATION = /[\\/]node_modules[\\/].*\.d\.[cm]?ts$/u;

function implementedNames(source: TypeScript.SourceFile): TypeScript.Expression[] {
  return source.statements
    .filter(ts.isClassDeclaration)
    .flatMap(({ heritageClauses }) => [...(heritageClauses ?? [])])
    .filter(({ token }) => token === ts.SyntaxKind.ImplementsKeyword)
    .flatMap(({ types }) => types.map(({ expression }) => expression));
}

function firstName(expression: TypeScript.Expression): string | undefined {
  const owner = chainEnd(expression, (inner) =>
    ts.isPropertyAccessExpression(inner) ? inner.expression : undefined,
  );
  return ts.isIdentifier(owner) ? owner.text : undefined;
}

function boundNames({ name, namedBindings }: TypeScript.ImportClause): string[] {
  const named =
    namedBindings === undefined || ts.isNamespaceImport(namedBindings)
      ? [namedBindings?.name]
      : namedBindings.elements.map((element) => element.name);
  return [name, ...named].flatMap((identifier) => identifier?.text ?? []);
}

function isFromInstalledPackage(
  source: TypeScript.SourceFile,
  name: string | undefined,
  { fileName, options }: ReadModule,
): boolean {
  return source.statements.filter(ts.isImportDeclaration).some((statement) => {
    const { importClause, moduleSpecifier } = statement;
    if (
      name === undefined ||
      importClause === undefined ||
      !ts.isStringLiteral(moduleSpecifier) ||
      !boundNames(importClause).includes(name)
    ) {
      return false;
    }
    const { resolvedModule } = ts.resolveModuleName(
      moduleSpecifier.text,
      fileName,
      options,
      ts.sys,
    );
    return (
      resolvedModule !== undefined && INSTALLED_DECLARATION.test(resolvedModule.resolvedFileName)
    );
  });
}

export function mayImplementContract(module: ReadModule): boolean {
  if (!(CLASS.test(module.text) && IMPLEMENTS.test(module.text))) {
    return false;
  }
  const source = ts.createSourceFile(module.fileName, module.text, ts.ScriptTarget.Latest);
  return implementedNames(source).some(
    (expression) => !isFromInstalledPackage(source, firstName(expression), module),
  );
}
