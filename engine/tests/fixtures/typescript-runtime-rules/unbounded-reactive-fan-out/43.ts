import { forkJoin, from, merge, combineLatest, zip, of, mergeMap, mergeAll, concatMap, bufferCount, toArray, map, defer, flatMap } from "rxjs";
from(ids.map((id) => from(fetch(id)))).pipe(mergeAll());