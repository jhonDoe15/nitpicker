import type { Repository } from 'typeorm';
export const load = (users: Repository<User>, team: string, input: Input) =>
  users
    .createQueryBuilder('user')
    .where('user.team = :team', { team })
    .andWhere('user.id IN (:...ids)', { ids: input.ids })
    .getMany();
