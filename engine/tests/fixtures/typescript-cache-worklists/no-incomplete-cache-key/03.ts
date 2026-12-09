import { useQuery } from '@tanstack/react-query';
function C() { const api = useApi(); return useQuery({ queryKey: ["a"], queryFn: () => api.get() }); }