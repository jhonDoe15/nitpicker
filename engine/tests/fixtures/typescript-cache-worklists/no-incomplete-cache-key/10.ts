import { useQuery } from '@tanstack/react-query';
function C({ id }) { return useQuery({ queryKey: key, queryFn: () => load(id) }); }