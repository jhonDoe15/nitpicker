import { readProjectFile, sourceFilesUnder } from '../../../../shared/renamed-clones/files.mts';
import { isGeneratedText } from '../../../../shared/rules/size/unwrappable-lines.mts';
import { codeExtensionNames } from '../layout.mts';

const EXTENSIONS = codeExtensionNames.map((name) => `.${name}`);

export function renamedSearchFiles(projectRoot: string, roots: readonly string[]): string[] {
  return sourceFilesUnder(projectRoot, roots, EXTENSIONS).filter((file) => {
    const text = readProjectFile(projectRoot, file);
    return text !== undefined && !isGeneratedText(text);
  });
}
