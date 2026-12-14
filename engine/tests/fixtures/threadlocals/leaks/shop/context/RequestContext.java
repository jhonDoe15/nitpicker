package shop.context;

/** Holders of per-request values; each field shows one shape of ThreadLocalNeverRemoved. */
public final class RequestContext {
    /** Set and removed by TenantFilter, another file: not reported. */
    static final ThreadLocal<String> TENANT = new ThreadLocal<>();
    /** Set by LocaleHandler and removed only by test code (test/shop/context): reported when the run reads main code only. */
    static final ThreadLocal<String> LOCALE = new ThreadLocal<>();
    /** An inheritable value set here and never removed: reported. */
    private static final InheritableThreadLocal<String> USER = new InheritableThreadLocal<>();
    /** A per-thread cache with an initial value: not reported, even with a set. */
    private static final ThreadLocal<StringBuilder> BUFFER = ThreadLocal.withInitial(StringBuilder::new);
    /** Cleared with set(null): not reported. */
    private static final ThreadLocal<String> TRACE = new ThreadLocal<>();
    /** Handed out by a getter, so a caller may clear it: not reported. */
    private static final ThreadLocal<String> SHARED = new ThreadLocal<>();
    /** Restored in a finally block, the save and restore idiom: not reported. */
    private static final ThreadLocal<String> SCOPE = new ThreadLocal<>();
    /** An anonymous subclass, which can clear the value in a method of its own: not reported. */
    private static final ThreadLocal<String> CUSTOM = new ThreadLocal<String>() {
        @Override
        protected String initialValue() {
            return "none";
        }
    };
    /** Public, so code outside the run (another module, a library's users) may clear it: not reported. */
    public static final ThreadLocal<String> REGION = new ThreadLocal<>();

    private RequestContext() {
    }

    public static void user(String name) {
        USER.set(name);
        REGION.set(name);
    }

    public static void trace(String id) {
        TRACE.set(id);
    }

    public static void endTrace() {
        TRACE.set(null);
    }

    public static ThreadLocal<String> shared() {
        SHARED.set("first");
        return SHARED;
    }

    public static void inScope(String scope, Runnable work) {
        String previous = SCOPE.get();
        SCOPE.set(scope);
        try {
            work.run();
        } finally {
            SCOPE.set(previous);
        }
    }

    public static void custom(String value) {
        CUSTOM.set(value);
        BUFFER.get().append(value);
        BUFFER.set(new StringBuilder());
    }
}
