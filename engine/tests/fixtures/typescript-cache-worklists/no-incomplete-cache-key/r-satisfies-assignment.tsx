import { useQuery } from '@tanstack/react-query';
function C(p) { let a; (a satisfies any) = p; useQuery({ queryKey: ["a", a], queryFn: () => p }); }
