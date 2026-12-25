import { existsSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { escapeRegExp } from '../../../../../shared/paths/glob.mts';
import { insideFolder } from '../../../../../shared/paths/contained-path.mts';
import type { PublicUser } from '../../../ingest/archunit.mts';
import { maskJavaSource } from '../../../source/java-masking.mts';

const SOURCE = /\.(?:java|kt)$/u;
const WIRING = /@(?:Configuration|SpringBootApplication|AutoConfiguration)\b/u;
const ANNOTATIONS = String.raw`(?:@[\w.]+(?:\([^)\n]*\))?\s+)*`;
const FORMS = {
  java: {
    type: new RegExp(
      `^${ANNOTATIONS}public\\s+(?:[a-z-]+\\s+)*(?:class|record|interface|enum)\\s`,
      'mu',
    ),
    method:
      /^[ \t]+public (?!(?:static )?(?:final )?(?:class|record|interface|enum) )[^\n=;(]+ \w+\(/mu,
  },
  kotlin: {
    type: new RegExp(
      `^${ANNOTATIONS}(?:(?:public|open|data|abstract|sealed)\\s+)*(?:class|interface|object)\\s`,
      'mu',
    ),
    method: /^\s+(?:(?:public|open|override|suspend|abstract|operator)\s+)*fun\s/mu,
  },
};

function offersAccess(file: string, simpleName: string): boolean {
  const text = maskJavaSource(readFileSync(file, 'utf8'));
  const { type, method } = file.endsWith('.kt') ? FORMS.kotlin : FORMS.java;
  const uses = new RegExp(`\\b${escapeRegExp(simpleName)}\\b`, 'u');
  return type.test(text) && method.test(text) && !WIRING.test(text) && uses.test(text);
}

function packageAbove(className: string): string {
  const [, , ...above] = className.split('.').toReversed();
  return above.toReversed().join('.');
}

export function publicUserFinder(
  projectRoot: string,
  fileOf: (className: string) => string | undefined,
): PublicUser {
  return (className) => {
    const file = fileOf(className);
    const packageName = packageAbove(className);
    if (file === undefined || packageName === '') {
      return undefined;
    }
    const folder = path.dirname(path.dirname(insideFolder(projectRoot, file, 'Class source')));
    const simpleName = path.basename(file).replace(SOURCE, '');
    const user = (existsSync(folder) ? readdirSync(folder).toSorted() : []).find(
      (name) => SOURCE.test(name) && offersAccess(path.join(folder, name), simpleName),
    );
    return user === undefined ? undefined : `${packageName}.${user.replace(SOURCE, '')}`;
  };
}
