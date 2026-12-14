declare const intl: { formatMessage(descriptor: object, values?: object): string };
declare const tag: (strings: TemplateStringsArray, ...values: unknown[]) => string;
declare const who: string;

export const tagged = intl.formatMessage({ defaultMessage: tag`Hello ${who}`, description: 'Tagged text' });
