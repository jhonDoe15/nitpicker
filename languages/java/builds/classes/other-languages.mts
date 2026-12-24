import { outerClass } from '../../ingest/class-names.mts';
import type { ClassSummary } from './class-summary.mts';

export const OTHER_LANGUAGES_REPORT = 'other-language-classes.txt';

const OTHER_LANGUAGE = /\.(?:groovy|scala)$/u;
const ARROW = ' -> ';

export type OtherLanguageClass = { readonly className: string; readonly sourceFile: string };

export function sourceLines(
  summaries: readonly Pick<ClassSummary, 'name' | 'sourceFile'>[],
): string[] {
  const lines = summaries.flatMap(({ name, sourceFile }) =>
    sourceFile !== undefined && OTHER_LANGUAGE.test(sourceFile)
      ? [`${outerClass(name.replaceAll('/', '.'))}${ARROW}${sourceFile}`]
      : [],
  );
  return [...new Set(lines)].toSorted();
}

export function parseSourceLines(text: string): OtherLanguageClass[] {
  return text
    .split(/\r?\n/u)
    .filter(Boolean)
    .map((line) => {
      const [className = '', ...sourceFile] = line.split(ARROW);
      return { className, sourceFile: sourceFile.join(ARROW) };
    });
}
