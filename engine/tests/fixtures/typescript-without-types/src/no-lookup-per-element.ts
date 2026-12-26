import { from, of, defer, mergeMap, concatMap, switchMap, flatMap, bufferCount, toArray, map, take, tap, filter } from "rxjs";
from(ids).pipe(concatMap((id) => from(fetch(id))));
