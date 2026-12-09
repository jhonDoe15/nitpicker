import { useQuery } from '@tanstack/react-query';
function C({ id }) { return useQuery(queryOptions<Item[]>({ queryKey: ["a", id], queryFn: () => load(id) })); }