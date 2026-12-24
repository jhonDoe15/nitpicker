import { withoutGradleComments } from '../../builds/narrowing/gradle-script.mts';

const TOML_COMMENTS = /("(?:\\.|[^"\\\n])*"|'[^'\n]*')|#[^\n]*/gu;

export function withoutComments(text: string, kind: 'code' | 'toml'): string {
  return kind === 'code'
    ? withoutGradleComments(text)
    : text.replaceAll(TOML_COMMENTS, (_whole: string, string: string | undefined) => string ?? ' ');
}
