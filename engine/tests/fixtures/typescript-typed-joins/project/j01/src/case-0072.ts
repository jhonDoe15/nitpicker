import { EntityManager, LoadStrategy } from '@mikro-orm/core';
import { Author } from './entities';
declare const em: EntityManager;
declare function pick(): LoadStrategy;
export async function run() {
return em.find(Author, {}, { populate: ['books', 'prizes'], strategy: pick() });
}
