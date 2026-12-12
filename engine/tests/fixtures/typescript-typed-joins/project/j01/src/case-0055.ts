import { EntityManager, EntityRepository, LoadStrategy } from '@mikro-orm/core';
import { Author } from './entities';
declare const em: EntityManager;
declare const authors: EntityRepository<Author>;
export async function run() {
return em.findOne(Author, {}, { populate: ['books', 'prizes'] as const });
}
