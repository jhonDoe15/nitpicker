import debounce from 'lodash/debounce';
function ForgotPassword() { const submit = useMemo(() => debounce(send, 250), []); return <form onSubmit={submit} />; }