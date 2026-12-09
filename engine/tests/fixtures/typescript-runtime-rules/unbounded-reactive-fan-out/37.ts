import { forkJoin, from, merge, combineLatest, zip, of, mergeMap, mergeAll, concatMap, bufferCount, toArray, map, defer, flatMap } from "rxjs";
import { HttpClient } from "@angular/common/http";
class Feeds { constructor(private readonly http: HttpClient) {} all(ids: string[]) { return from(ids).pipe(mergeMap((id) => this.http.get(id), 6)); } }