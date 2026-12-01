import { Injectable } from "@nestjs/common";
import { MissingResource, OrderMissing } from "./errors";
@Injectable() export class OrdersService {
  find(id: string): string { if (id === "") { throw new MissingResource(); } return this.load(id); }
  private load(id: string): string { if (id === "x") { throw new OrderMissing(); } return id; }
  safe(id: string): string { try { return this.find(id); } catch { return ""; } }
}
