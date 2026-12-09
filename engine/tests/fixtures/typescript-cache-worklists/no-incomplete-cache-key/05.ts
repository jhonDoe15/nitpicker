import { useQuery } from '@tanstack/react-query';
function C() { const base = "x"; return useQuery({ queryKey: ["a"], queryFn: () => load(base) }); }