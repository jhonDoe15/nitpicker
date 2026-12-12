import debounce from 'lodash/debounce';
function ForgotPassword() { const submit = (e: E) => { const d = debounce(send, 250); d(e); }; return <form onSubmit={submit} />; }