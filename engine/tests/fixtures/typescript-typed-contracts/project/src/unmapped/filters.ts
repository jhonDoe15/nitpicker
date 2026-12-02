import { Catch } from "@nestjs/common";
import { DomainError, GloballyMapped, NamedByCatchAll, PermissionDenied, QuotedErr, ShortErr } from "./errors";
@Catch(ShortErr) export class ShortFilter { catch(error: unknown) { return error; } }
@Catch(QuotedErr) export class QuotedFilter { catch(error: unknown) { return error; } }
@Catch(PermissionDenied) export class PermissionFilter { catch(error: unknown) { return error; } }
@Catch(DomainError) export class DomainFilter { catch(error: unknown) { return error; } }
@Catch(GloballyMapped) export class GlobalFilter { catch(error: unknown) { return error; } }
@Catch() export class AllFilter {
  catch(error: unknown) { if (error instanceof NamedByCatchAll) { return 404; } return 500; }
}
