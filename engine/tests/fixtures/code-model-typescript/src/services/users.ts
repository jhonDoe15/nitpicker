import { repo } from '../store/repo';

export const findUser = (id: string) => repo.find(id);
export function saveUser(id: string, total: number) {
  return repo.save(id, total);
}
export default { remove: (id: string) => repo.remove(id) };
