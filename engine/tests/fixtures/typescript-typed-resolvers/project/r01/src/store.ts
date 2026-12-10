import { Repository } from 'typeorm';
export class Owner { id = ""; }
export class ViewService {
  constructor(private readonly viewRepository: Repository<Owner>) {}
  async ownerOf(id: string) { return this.viewRepository.findOneBy({ id }); }
  label(id: string) { return `view ${id}`; }
}
