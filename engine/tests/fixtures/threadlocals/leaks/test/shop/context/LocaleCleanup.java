package shop.context;

/** Test code that clears RequestContext.LOCALE: it counts only when the run is not narrowed to main sources. */
public class LocaleCleanup {
    public void afterEach() {
        RequestContext.LOCALE.remove();
    }
}
