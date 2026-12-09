import { useQuery } from '@tanstack/react-query';
function C<T>({ id }) { return useQuery({ queryKey: ["a", id], queryFn: (): Promise<T[]> => load(id) }); }