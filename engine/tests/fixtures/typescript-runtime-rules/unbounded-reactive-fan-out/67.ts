import { from, mergeMap } from "rxjs";
from(ids).pipe(mergeMap((id) => from(fetch(id)), undefined));