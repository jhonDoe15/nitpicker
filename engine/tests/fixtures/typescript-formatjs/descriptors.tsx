import { defineMessage, defineMessages, FormattedMessage } from 'react-intl';

declare const someText: string;
declare const intl: { formatMessage(descriptor: object, values?: object): string };

export const messages = defineMessages({
  greeting: { id: 'greeting', defaultMessage: 'Hello there', description: 'Greeting on the home page' },
  missing: { id: 'missing', description: 'No text yet' },
  dynamic: { id: 'dynamic', defaultMessage: someText, description: 'Text from a variable' },
  bare: { id: 'bare', defaultMessage: 'Saved changes' },
  empty: { id: 'empty', defaultMessage: 'Saved', description: '' },
});

export const joined = intl.formatMessage({
  defaultMessage: 'Hello ' + 'world',
  description: 'Joined literal',
});

export const typed = defineMessage({ defaultMessage: `Typed text` as string, description: 'Wrapped text' });

export function Banner() {
  return <FormattedMessage id="banner" description="Banner title" />;
}
