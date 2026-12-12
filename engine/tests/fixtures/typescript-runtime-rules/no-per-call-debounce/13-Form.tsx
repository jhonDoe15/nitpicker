import debounce from 'lodash/debounce';
function ForgotPassword() { const submit = useCallback(debounce(send, 250), []); return <form onSubmit={submit} />; }