function CopyButton() {
  const [copied, setCopied] = useState(false);
  useEffect(() => { setTimeout(() => setCopied(false), 2000); }, []);
  return <button onClick={onCopy}>copy</button>;
}