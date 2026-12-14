import { defineMessage, FormattedMessage } from 'react-intl';

declare const intl: { formatMessage(descriptor: object, values?: object, options?: object): string };
declare const user: string;
declare const values: object;
declare const opts: object;

export const missing = intl.formatMessage(
  { defaultMessage: 'Hi {user}, you have {count} items', description: 'Greeting with count' },
  { user },
);
export const unused = intl.formatMessage({ defaultMessage: 'Hi {user}', description: 'Greeting' }, { user, extra: 1 });
export const ignored = intl.formatMessage(
  { defaultMessage: 'Hi <b>{user}</b>', description: 'Tags read as text' },
  { user },
  { ignoreTag: true },
);
export const unread = intl.formatMessage({ defaultMessage: 'Hi {user}', description: 'Options unread' }, {}, opts);
export const spread = intl.formatMessage({ defaultMessage: 'Hi {user}', description: 'Spread values' }, { ...values });
export const declared = defineMessage({ defaultMessage: 'Hi {user}', description: 'Declared only' });

export function Greeting({ user }: { user: string }) {
  return (
    <>
      <FormattedMessage defaultMessage="Hello {user}" description="Missing user" />
      <FormattedMessage defaultMessage="Hello {user}" description="Values from a variable" values={values} />
      <FormattedMessage defaultMessage="Hello {user}" description="Values as an object" values={{ user, other: 1 }} />
    </>
  );
}
