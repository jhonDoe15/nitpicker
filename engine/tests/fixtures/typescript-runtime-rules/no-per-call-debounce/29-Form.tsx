import debounce from 'lodash/debounce';
function ForgotPassword() { const submit = (e: E) => { debounce(sendResetEmail, 250)(e); }; return <form onSubmit={submit} />; }