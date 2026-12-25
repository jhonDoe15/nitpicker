import type { Repository } from 'typeorm';
export const load = (users: Repository<User>) =>
  users.createQueryBuilder('user').where('user.state IN (:...states)', { states: ['new', 'open'] }).getMany();
