import memoize from 'memoize-one';
export const price = memoize((sku: string, currency: string) => convert(sku, currency));
