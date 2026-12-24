import { spaces } from '../../ingest/source-text.mts';
import { matchingClose } from '../../../../shared/source-text/brackets/matching-close.mts';

const ANNOTATION_START = /@(?!interface\b)[\w.]+\s*/g;

export function withoutAnnotations(text: string): string {
  let result = '';
  let done = 0;
  for (const match of text.matchAll(ANNOTATION_START)) {
    const after = match.index + match[0].length;
    const end = text[after] === '(' ? matchingClose(text, after, '()') + 1 : after;
    if (match.index >= done && end > 0) {
      result += text.slice(done, match.index) + spaces(text.slice(match.index, end));
      done = end;
    }
  }
  return result + text.slice(done);
}
