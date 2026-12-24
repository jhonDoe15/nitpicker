import { Producer } from 'kafkajs';
import { PrismaClient as JsClient } from './generated/js';
import { PrismaClient as OldClient } from './generated/old';
import { PrismaClient as TsClient } from './generated/ts/client';
export declare const producer: Producer;
export const js = new JsClient();
export const old = new OldClient();
export const ts = new TsClient();
export async function saveJs(id: string) { return js.order.create({ data: { id } }); }
export async function saveOld(id: string) { return old.order.create({ data: { id } }); }
export async function saveTs(id: string) { return ts.order.create({ data: { id } }); }
