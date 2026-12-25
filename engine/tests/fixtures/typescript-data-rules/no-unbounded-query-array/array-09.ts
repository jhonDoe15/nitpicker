import type { Repository } from 'typeorm';
export const load = (users: Repository<User>, ids: string[]) =>
  users.createQueryBuilder('user').where('user.id IN (:...ids)', { ids: ids.slice(0, 500) }).getMany();
