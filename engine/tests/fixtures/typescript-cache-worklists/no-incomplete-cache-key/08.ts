import { useQuery } from '@tanstack/react-query';
function C() { return useQuery({ queryKey: ["a"], queryFn: () => load(MODULE_CONSTANT) }); }