import { from, mergeMap, merge, asyncScheduler } from "rxjs";
declare const queue: { schedule(work: () => void): unknown }; export function all(ids: string[]) { return merge(...ids.map((id) => from(fetch(id))), queue); }
