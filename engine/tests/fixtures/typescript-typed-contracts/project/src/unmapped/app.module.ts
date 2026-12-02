import { APP_FILTER, Module } from "@nestjs/common";
import { GlobalFilter, QuotedFilter, ShortFilter } from "./filters";
const useClass = ShortFilter;
@Module({ providers: [{ provide: APP_FILTER, useClass: GlobalFilter }, { provide: APP_FILTER, useClass }] })
export class AppModule {}
@Module({ providers: [{ "provide": APP_FILTER, "useClass": QuotedFilter }] }) export class OtherModule {}
