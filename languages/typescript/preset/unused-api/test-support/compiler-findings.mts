import path from 'node:path';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import type { Finding } from '../../../../../shared/values/findings.mts';
import { resolveLayoutFor } from '../../layout.mts';
import { createContext } from '../context.mts';
import { unusedApiFindings } from '../findings.mts';
import { collectReferences } from '../references/references.mts';
import { collectTargets, registerWrapperAliases } from '../syntax/declarations.mts';
import { loadPackages } from '../workspace/packages.mts';
import { createProject, removeProject } from './project.mts';

const ts = typescriptApi();
const OPTIONS = {
  allowJs: true,
  jsx: ts.JsxEmit.ReactJSX,
  module: ts.ModuleKind.Preserve,
  noEmit: true,
  strict: true,
  target: ts.ScriptTarget.ESNext,
  types: [],
};

/** What the fixers find unused, with the compiler of this process, before they take it out. */
export function compilerFindings(
  files: Readonly<Record<string, string>>,
  preset?: string,
): Finding[] {
  const projectRoot = createProject(files);
  try {
    const layout = resolveLayoutFor(preset === undefined ? {} : { preset });
    const rootNames = Object.keys(files).map((file) => path.join(projectRoot, file));
    const program = ts.createProgram({ rootNames, options: OPTIONS });
    const packagesInfo = loadPackages(projectRoot, layout);
    const context = {
      ...createContext({ program, projectRoot, layout, packagesInfo }),
      react: preset === undefined,
    };
    const registry = collectTargets(context);
    registerWrapperAliases(context, registry);
    collectReferences(context, registry);
    return unusedApiFindings(registry, {
      owned: context.owned,
      analyzerName: 'structure',
      isExcepted: () => false,
    });
  } finally {
    removeProject(projectRoot);
  }
}
