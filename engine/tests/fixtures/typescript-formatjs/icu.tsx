import { defineMessages } from 'react-intl';

declare const intl: { formatMessage(descriptor: object, values?: object, options?: object): string };
declare const t: (descriptor: object, values?: object) => string;
declare const bold: (chunks: string) => string;
declare const n: number;
declare const m: number;
declare const count: number;
declare const name: string;
declare const size: number;

export const complex = intl.formatMessage(
  {
    defaultMessage: '{a, select, x {1} y {2} z {3} other {4}} {b, select, x {1} y {2} z {3} w {4} v {5} other {6}}',
    description: 'Too many sentences',
  },
  { a: 'x', b: 'y' },
);

export const plurals = intl.formatMessage(
  { defaultMessage: '{n, plural, one {# cat} other {# cats}} and {m, plural, one {# dog} other {# dogs}}', description: 'Two counts' },
  { n, m },
);

export const offset = intl.formatMessage(
  { defaultMessage: '{n, plural, offset:1 one {# guest} other {# guests}}', description: 'Guests' },
  { n },
);

export const number = intl.formatMessage({ defaultMessage: '{count, number}', description: 'A number' }, { count });
export const argument = intl.formatMessage({ defaultMessage: '{name}', description: 'A name' }, { name });

export const spaced = intl.formatMessage({ defaultMessage: 'Hello  world', description: 'Two spaces' });
export const tagged = intl.formatMessage({ defaultMessage: '<b>Hi</b> and  more', description: 'Tag first' }, { b: bold });
export const blank = intl.formatMessage({ defaultMessage: '  ', description: 'Only spaces' });

export const one = intl.formatMessage(
  { defaultMessage: '{n, plural, one {1 file} other {# files}}', description: 'Files' },
  { n },
);
export const oneThroughT = t({ defaultMessage: '{n, plural, one {1 file} other {# files}}', description: 'Files from t' }, { n });
export const spacedThroughT = t({ defaultMessage: 'Saved  twice', description: 'Spaces through t' });

export const repeated = intl.formatMessage(
  { defaultMessage: '{n} {n, plural, one {item} other {items}}', description: 'Repeated count' },
  { n },
);
export const inside = intl.formatMessage(
  { defaultMessage: '{n, plural, one {{n} item} other {{n} items}}', description: 'Count inside' },
  { n },
);

export const leading = intl.formatMessage({ defaultMessage: ' leading text', description: 'Leading space' });
export const trailing = intl.formatMessage({ defaultMessage: 'trailing text ', description: 'Trailing space' });
export const unit = intl.formatMessage({ defaultMessage: '{size}MB', description: 'A size' }, { size });
export const both = intl.formatMessage({ defaultMessage: ' both ', description: 'Both sides' });
export const counter = intl.formatMessage({ defaultMessage: '{count}件', description: 'Japanese count' }, { count });

export const invalid = intl.formatMessage(
  { defaultMessage: '{n, plural, one {# cat}}', description: 'No other branch' },
  { n },
);
export const declared = defineMessages({
  broken: { defaultMessage: '{oops', description: 'Unclosed argument' },
  after: { defaultMessage: 'Two  spaces', description: 'After a broken message' },
});
export const ignoring = intl.formatMessage(
  { defaultMessage: '<b>bold', description: 'Unclosed tag' },
  undefined,
  { ignoreTag: true },
);
