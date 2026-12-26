import { Repository } from "typeorm"; export async function run(orderRepo) { return !!(await orderRepo.findOneBy({ a: 1 })); }
