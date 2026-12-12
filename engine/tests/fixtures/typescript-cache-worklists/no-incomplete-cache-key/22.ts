import { useQuery } from '@tanstack/react-query';
function C(a, b) { return useQuery({ queryKey: ["a"], queryFn: async function () { return load(a, b); } }); }