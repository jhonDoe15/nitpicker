import { useTranslation } from 'react-i18next';

export function Greeting({ name }: { name: string }) {
  const { t } = useTranslation();
  return <p>{t('greeting', { name })}</p>;
}
