import { map } from 'rxjs'; export const run = (source) => source.pipe(map((x) => x)).pipe(take(1));
