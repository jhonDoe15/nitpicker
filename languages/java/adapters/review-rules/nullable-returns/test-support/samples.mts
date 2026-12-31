import { PROJECT, useTempProjects } from '../../test-support/temp-projects.mts';
import { readNullableReturnFindings } from '../nullable-returns.mts';

const ROOT = 'src/main/java/';
const projectWith = useTempProjects('nitpicker-nullable-');

export const MARK = '// flagged';

function flagged(text: string): number[] {
  return text.split('\n').flatMap((line, index) => (line.includes(MARK) ? [index + 1] : []));
}

type Files = Readonly<Record<string, string>>;

function findingsIn(files: Files) {
  const placed = Object.entries(files).map(([file, text]) => [`${ROOT}${file}`, text] as const);
  const root = projectWith(Object.fromEntries(placed));
  return readNullableReturnFindings(root, { projects: [PROJECT], kotlin: false });
}

export function reported(files: Files): string[] {
  return findingsIn(files).map(
    ({ path, location }) => `${path.replace(ROOT, '')}:${String(location.line)}`,
  );
}

export function messages(files: Files): string[] {
  return findingsIn(files).map(({ message }) =>
    message.replaceAll(ROOT, '').replace(/ If this is intended, add .*$/u, ''),
  );
}

export function flaggedReport(text: string): { found: string[]; marked: string[] } {
  return {
    found: reported({ 'Sample.java': text }),
    marked: flagged(text).map((line) => `Sample.java:${String(line)}`),
  };
}

export function peers(name: string, count = 6): string {
  return Array.from(
    { length: count },
    (_, index) =>
      `  boolean ${name}Peer${String(index)}(String key) { return ${name}(key) != null; }\n`,
  ).join('');
}

export function sample(body: string): string {
  return `package shop;\nimport java.util.*;\nclass Sample {\n${body}\n}\n`;
}
