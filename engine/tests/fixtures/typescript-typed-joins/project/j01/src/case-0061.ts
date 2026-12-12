import { EntityManager, EntityRepository, LoadStrategy } from '@mikro-orm/core';
import { Author } from './entities';
declare const em: EntityManager;
declare const authors: EntityRepository<Author>;
export async function run() {
const strategy = 'joined';
return em.find(Author, {}, { populate: ['books', 'prizes'], strategy });
}
