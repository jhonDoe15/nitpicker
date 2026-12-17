import type { ConventionSource } from '../../../../../core/conventions/typed/convention-types.mts';

export type OutsideDeclaration = { file: string; formatter: string; aosp: boolean };

const MAX_FILES = 50;
const PRE_COMMIT = /(?:^|\/)\.pre-commit-config\.ya?ml$/u;
const CI_FILE = new RegExp(
  [
    String.raw`(?:^|/)(?:\.github/workflows/[^/]+\.ya?ml|\.gitlab-ci\.yml|Jenkinsfile`,
    String.raw`|\.circleci/config\.yml|azure-pipelines\.yml|bitbucket-pipelines\.yml)$`,
  ].join(''),
  'u',
);
const HOOK_FILE = /(?:^|\/)(?:\.githooks|\.git-hooks|\.husky)\/[^/]+$/u;
const IDE_FILE = /(?:^|\/)\.idea\/(?<name>google|palantir)-java-format\.xml$/u;
const SKIPPED_DIRECTORY = /(?:^|\/)(?:node_modules|build|target|out|\.gradle)\//u;
const LINE_COMMENT = /(?:^|\s)(?:#|\/\/).*$/gmu;
const PALANTIR = /palantir-java-format|palantirjavaformat|com\.palantir\.java-format/iu;
const GOOGLE =
  /google-java-format|googlejavaformat|pretty-format-java|fmt-maven-plugin|com\.spotify\.fmt/iu;
const PALANTIR_FLAG = /pretty-format-java(?:[^\n]*\n){0,4}[^\n]*--palantir\b/u;
const AOSP = /--aosp\b/u;
const ENABLED = /name="enabled"\s+value="(?:true|ENABLED)"/u;
const AOSP_STYLE = /name="style"\s+value="AOSP"/u;

function isCandidate(file: string): boolean {
  if (SKIPPED_DIRECTORY.test(file)) {
    return false;
  }
  return [PRE_COMMIT, CI_FILE, HOOK_FILE, IDE_FILE].some((pattern) => pattern.test(file));
}

function ideDeclaration(file: string, text: string): OutsideDeclaration | undefined {
  const name = IDE_FILE.exec(file)?.groups?.['name'];
  if (name === undefined || !ENABLED.test(text)) {
    return undefined;
  }
  return { file, formatter: name, aosp: name === 'google' && AOSP_STYLE.test(text) };
}

function commandDeclaration(file: string, text: string): OutsideDeclaration | undefined {
  const code = text.replaceAll(LINE_COMMENT, '');
  if (PALANTIR_FLAG.test(code)) {
    return { file, formatter: 'palantir', aosp: false };
  }
  const palantir = PALANTIR.test(code);
  if (palantir === GOOGLE.test(code)) {
    return undefined;
  }
  return palantir
    ? { file, formatter: 'palantir', aosp: false }
    : { file, formatter: 'google', aosp: AOSP.test(code) };
}

/**
 * Java formatters a project runs outside its build: a pre-commit hook, a CI step, a git hook script, or an
 * IntelliJ formatter plugin turned on in a checked-in `.idea` file.
 */
export function outsideBuildDeclarations(source: ConventionSource): OutsideDeclaration[] {
  const files = source.paths().filter(isCandidate).sort().slice(0, MAX_FILES);
  const texts = source.readMany(files);
  return files.flatMap((file) => {
    const text = texts.get(file);
    if (text === undefined) {
      return [];
    }
    const found = IDE_FILE.test(file) ? ideDeclaration(file, text) : commandDeclaration(file, text);
    return found === undefined ? [] : [found];
  });
}
