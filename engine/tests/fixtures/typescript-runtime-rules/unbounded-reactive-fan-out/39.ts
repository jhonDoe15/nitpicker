import { forkJoin, from, merge, combineLatest, zip, of, mergeMap, mergeAll, concatMap, bufferCount, toArray, map, defer, flatMap } from "rxjs";
from(ids).pipe(flatMap((id) => defer(() => fetch(id))));