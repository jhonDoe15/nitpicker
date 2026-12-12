import { useTranslation } from 'react-i18next';

export function Greeting({ name, items }: { name: string; items: number }) {
  const { t, i18n } = useTranslation();
  const [translate] = useTranslation();
  const summary = t('summary', { name });
  const safe = t('safe', { count: items, total: items.toFixed(2), label: 'fixed' });
  const own = i18n.t('own', { name });
  const unused = translate('unused', { name });
  return (
    <section>
      <p>{t('greeting', { name })}</p>
      <p title={t('title', { name })}>{summary}</p>
      <p>{own}</p>
      <p>{safe}</p>
      <p dangerouslySetInnerHTML={{ __html: t('html', { name }) }} />
      <p>{t('plain', { count: items })}</p>
      <p>{t('opt-out', { name, interpolation: { escapeValue: true } })}</p>
      <p>{unused ? 'yes' : t('wrapped', { name })}</p>
    </section>
  );
}
