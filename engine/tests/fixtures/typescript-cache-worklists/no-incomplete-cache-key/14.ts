import { useQuery } from '@tanstack/react-query';
function C(o) { const req = toRequest(o); return useQuery({ queryKey: ["a", req], queryFn: () => load(o) }); }