import { useQuery } from '@tanstack/react-query';
function C({ id }) { return useQuery({ queryKey: ["a", id], queryFn: async () => { const local = id + 1; return load(local); } }); }