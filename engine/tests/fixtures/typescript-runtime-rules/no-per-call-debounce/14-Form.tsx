import debounce from 'lodash/debounce';
function ForgotPassword() { const ref = useRef(debounce(send, 250)); const submit = ref.current; return <form onSubmit={submit} />; }