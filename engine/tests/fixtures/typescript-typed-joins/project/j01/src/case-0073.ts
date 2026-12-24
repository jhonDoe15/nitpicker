import { EntityManager, LoadStrategy } from '@mikro-orm/core';
import { Author } from './entities';
declare const em: EntityManager;
export async function run() {
return em.find(Author, {}, { populate: ['books', 'prizes'], strategy: undefined });
}
