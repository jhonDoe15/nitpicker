import memoize from 'lodash/memoize';
export const price = memoize(
  (sku: string, currency: string) => convert(sku, currency),
  (sku, currency) => `${sku}:${currency}`,
);
