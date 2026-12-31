package p;

public class XSpelView {
    XSpelView() {
        this(1);
    }

    XSpelView(int n) {
    }

    static Object made() {
        new XSpelView();
        new XSpelView(2); return new XSpelView();
    }

    java.util.function.Supplier<Object> referred() {
        return XSpelView::new;
    }

    static class SPELVIEW {
    }

    Object nested() {
        return new SPELVIEW();
    }
}
