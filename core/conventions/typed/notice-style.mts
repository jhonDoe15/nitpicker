import type { StyleContext, StyleFactory } from './convention-types.mts';

/** A style that adds only summary notices, read from the style context. */
export function noticeStyle(notices: (context: StyleContext) => string[]): StyleFactory {
  return (context) => ({
    unused: {},
    project: {},
    note: () => undefined,
    summary: () => notices(context),
  });
}
