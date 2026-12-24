import { ownerName, type CallView } from '../call-views.mts';
import { REPLACERS, STRING_STEPS } from './text-receivers.mts';
import { wordsOf as untypedWordsOf } from '../../../../../../../../shared/naming/secret-words.mts';

const wordsOf: (name: string) => string[] = untypedWordsOf;

const SOCKETS = new Set(['connection', 'socket', 'ws', 'websocket', 'peer']);
const DRIVER_HELPERS = new Set(['createParameter', 'createGeneratedMap']);

function rewritesText({ args, textual }: CallView): boolean {
  const replacement = args[1];
  const replaces = replacement?.type === 'text' || replacement?.type === 'function';
  return textual && args.length === 2 && replaces;
}

function replacesText(view: CallView): boolean {
  if (view.method === undefined || !REPLACERS.has(view.method)) {
    return false;
  }
  return view.args[0]?.type === 'pattern' || rewritesText(view);
}

function sendsOverSocket(view: CallView): boolean {
  const owner = ownerName(view);
  return view.method === 'send' && owner !== undefined && SOCKETS.has(wordsOf(owner).at(-1) ?? '');
}

export function isPlainCall(view: CallView): boolean {
  const { method } = view;
  return (
    method !== undefined &&
    (DRIVER_HELPERS.has(method) ||
      replacesText(view) ||
      sendsOverSocket(view) ||
      STRING_STEPS.has(method))
  );
}
