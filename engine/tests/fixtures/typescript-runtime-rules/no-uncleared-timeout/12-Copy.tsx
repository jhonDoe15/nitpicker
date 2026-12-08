function CopyButton() {
  const [copied, setCopied] = useState(false);
  const onCopy = () => { clearTimeout(ref.current); setTimeout(() => setCopied(false), 2000); };
  return <button onClick={onCopy}>copy</button>;
}