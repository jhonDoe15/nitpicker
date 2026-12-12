import { useQuery } from '@tanstack/react-query';
function C() { const { t } = useTranslation(); return useQuery({ queryKey: ["a"], queryFn: () => load(t) }); }