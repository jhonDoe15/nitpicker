import { repo } from '../store/repo';

export class OrderService {
  constructor(private readonly clock: () => number) {}

  find(id: string) {
    return repo.find(id);
  }

  async save(id: string, total: number) {
    return await repo.save(id, total);
  }

  remove(id: string) {
    repo.remove(id);
  }

  count() {
    return repo.count();
  }

  private stamp() {
    return this.clock();
  }
}
