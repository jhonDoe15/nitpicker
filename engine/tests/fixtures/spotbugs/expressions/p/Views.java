package p;

public class Views
        extends XSpelView {
    @Deprecated
    public Views()
    {
        System.out.println();
    }

    Views(int n) {
        super(n);
    }

    static Object anonymous() {
        return new XSpelView()
                {
                    int q;
                };
    }

    static Object plain() {
        return new Views();
    }
}
