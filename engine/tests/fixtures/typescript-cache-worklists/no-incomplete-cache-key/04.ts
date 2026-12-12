import { useQuery } from '@tanstack/react-query';
function C() { const qc = useQueryClient(); return useQuery({ queryKey: ["a"], queryFn: () => qc.get() }); }