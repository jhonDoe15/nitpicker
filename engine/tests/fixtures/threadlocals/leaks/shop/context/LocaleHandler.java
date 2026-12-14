package shop.context;

/** Sets fields of RequestContext and of its own from another file. */
public class LocaleHandler {
    /** An instance field set through this and never removed: reported. */
    private final ThreadLocal<String> lastPath = new ThreadLocal<>();
    /** Passed to a method, which may clear it: not reported. */
    private final ThreadLocal<String> handedOver = new ThreadLocal<>();

    public void handle(String locale, String path) {
        RequestContext.LOCALE.set(locale);
        this.lastPath.set(path);
        handedOver.set(path);
        register(handedOver);
    }

    private void register(ThreadLocal<String> value) {
        value.get();
    }
}
