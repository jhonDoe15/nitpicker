import { useQuery } from '@tanstack/react-query';
function C(p) { const { ...a } = p; useQuery({ queryKey: ["a", a], queryFn: () => p }); }
