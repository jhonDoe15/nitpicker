import { DateTime } from 'luxon';
export const show = (all: DateTime[]) =>
  all.map((at) => at.toLocaleString(DateTime.DATETIME_MED, { locale: 'en' }));
