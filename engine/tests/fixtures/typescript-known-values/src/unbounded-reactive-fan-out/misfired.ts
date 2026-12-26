import { from, mergeMap, merge, asyncScheduler } from "rxjs";
export function one(text: string) { return from(text).pipe(mergeMap((id: string) => fetch(id))); }
