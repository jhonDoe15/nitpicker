import { Repository } from 'typeorm';
export async function f1(repo, ids, n) {
  return repo.createQueryBuilder('u').where('u.id = :id', { id: ids }).getMany();
}
export async function f2(repo, ids, n) {
  return repo.createQueryBuilder('u').where('u.id IN (:...ids)', n).getMany();
}
export async function f3(repo, ids, n) {
  return repo.createQueryBuilder('u').where(n, { ids }).getMany();
}
export async function f4(repo, ids, n) {
  return repo
    .createQueryBuilder('u')
    .where('u.id IN (:...ids)', { ...n, more: ids })
    .getMany();
}
export async function f5(repo, ids, n) {
  if (ids.length === 0) return [];
  return repo.createQueryBuilder('u').where('u.id IN (:...ids)', { ids }).getMany();
}
export async function f6(repo, ids, n) {
  return where('u.id IN (:...ids)', { ids });
}
export async function f7(repo, ids, n) {
  return repo.createQueryBuilder('u').where(`u.${n} IN (:...some)`, { some: ids }).getMany();
}
export async function f8(repo, ids, n) {
  return repo
    .createQueryBuilder('u')
    .where('u.on')
    .orWhere('u.id NOT IN (:...ids)', { ids, n })
    .getMany();
}
export async function f9(repo, ids, n) {
  return repo
    .createQueryBuilder('u')
    .where('u.id IN (:...ids) OR u.x IN (:...n)', { ids, n })
    .getMany();
}
