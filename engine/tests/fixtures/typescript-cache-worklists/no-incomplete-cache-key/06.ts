import { useQuery } from '@tanstack/react-query';
function C({ id }) { return useQuery({ queryKey: ["a", id], queryFn: ({ signal }) => load(id, signal) }); }