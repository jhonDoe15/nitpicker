function CopyButton() {
  const [copied, setCopied] = useState(false);
  const mounted = useRef(true); const onCopy = () => { setTimeout(() => { if (mounted.current) { setCopied(false); } }, 2000); };
  return <button onClick={onCopy}>copy</button>;
}