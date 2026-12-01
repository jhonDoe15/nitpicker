import { Catch, Controller, Get, Post, Resolver, UseFilters } from "@nestjs/common";
import * as errors from "./errors";
import { PermissionDenied as Denied } from "./errors";
import { DomainFilter, PermissionFilter } from "./filters";
import { OrdersService } from "./orders.service";
const Renamed = errors.PermissionDenied;
@Controller() export class A { @Get() a() { throw new errors.ProductMissing(); } }
@Controller() export class B { @Get() b() { throw new Error("plain"); } }
@Controller() @UseFilters(PermissionFilter) export class C { @Get() c() { throw new errors.PermissionDenied(); } }
@Controller() export class D { @Get() @UseFilters(new DomainFilter()) d() { throw new errors.OrderMissing(); } }
@Controller() export class E { @Get() e() { throw new errors.GloballyMapped(); } }
@Controller() export class F { @Get() f() { throw new errors.NamedByCatchAll(); } }
@Controller() export class G { constructor(private readonly orders: OrdersService) {} @Get() g() { return this.orders.safe("1"); } }
@Controller() export class H { @Get() h() { try { throw new errors.PermissionDenied(); } catch { return 1; } } }
export class NotAController { @Get() i() { throw new errors.PermissionDenied(); } }
@Controller() export class J { helper() { throw new errors.PermissionDenied(); } }
@Controller() export class K { @Get() k() { throw new errors.PermissionDenied(); } }
@Controller() @UseFilters(PermissionFilter) export class L { @Post() l() { throw new errors.OrderMissing(); } }
@Controller() export class M { constructor(private readonly orders: OrdersService) {} @Get() m() { return this.orders.find("1"); } }
@Controller() @UseFilters(DomainFilter) export class N { constructor(private readonly orders: OrdersService) {} @Get() n() { return this.orders.find("1"); } }
@Controller() export class O { @Get() o() { throw new errors.ShortErr(); } @Post() p() { throw new errors.QuotedErr(); } }
@Controller() export class T { @Get() t() { return [1].map(() => { throw new errors.PermissionDenied(); }); } }
@Controller() export class Q { @Get() q() { const later = () => { throw new errors.PermissionDenied(); }; return later.length; } }
@Controller() export class R { constructor(private readonly orders: OrdersService) {} @Get() r() { return Promise.resolve().then(() => this.orders.find("1")).catch(() => null); } }
@Catch(Error) class ErrorFilter { catch(error: unknown) { if (error instanceof errors.MissingResource) { return 404; } return 500; } }
@Controller() @UseFilters(ErrorFilter) export class S { @Get() s() { throw new errors.MissingResource(); } }
@Catch(Error) class BareErrorFilter { catch(error: unknown) { return error; } }
@Controller() @UseFilters(BareErrorFilter) export class U { @Get() u() { throw new errors.PermissionDenied(); } }
function mixin<T extends new (...args: any[]) => object>(base: T) { return class extends base {}; }
class Mixed extends mixin(Error) {}
@Controller() export class V { @Get() v() { throw new Mixed(); } }
@Resolver() export class W { @Get() w() { throw new Denied(); } }
@Controller() export class X { @Get() x() { throw new Renamed(); } }
@Controller() export class Y { @Get() y() { throw (new errors.PermissionDenied()); } }
@Controller() export class Z { @Get() z() { try { return 1; } catch { throw new errors.PermissionDenied(); } } }
