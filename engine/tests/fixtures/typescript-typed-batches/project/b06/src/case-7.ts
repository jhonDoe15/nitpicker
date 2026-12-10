import { Repository } from 'typeorm';
import { User, Code, BigThing, Token, Member } from './entities';
import { Note, Price, Coupon, Plain } from './entities';
export async function run(id: number, key: string) { declare const rows: { findUnique(args: object): Promise<null> }; await rows.findUnique({ id }); }