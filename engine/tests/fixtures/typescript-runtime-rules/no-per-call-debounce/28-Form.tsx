import debounce from 'lodash/debounce';
function ForgotPassword() { const submit = debounce(sendResetEmail, 250); return <form onSubmit={submit} />; }