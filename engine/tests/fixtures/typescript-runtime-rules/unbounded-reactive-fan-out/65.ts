import { from, mergeMap } from "rxjs";
from(batch.ids).pipe(mergeMap((id) => from(fetch(id))));