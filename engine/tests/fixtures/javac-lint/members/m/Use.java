package m;

class Use extends Base {
    public static void st() {}

    public static void gone(int x) {}

    public static void fine() {}

    int labels(int x, Color color, Object o) {
        switch (x) {
            case Old.OK:
                return 1;
            case Old.F:
                return 2;
            case Co.K:
                return 3;
            default:
                break;
        }
        switch (color) {
            case RED -> x++;
            case GREEN -> x--;
        }
        switch (o) {
            case Old old when old != null -> x++;
            case Old.P p -> x--;
            default -> {}
        }
        return x;
    }

    void members(Outside outside, R r, Explicit explicit) {
        Outside.Nest other = null;
        Outside.Nest nest = new Outside.Nest();
        int a = r.a();
        String s = r.s();
        long gone = r.gone();
        int b = explicit.b();
    }
}

class Sub extends Outside.In {
    Sub(Outside outside) {
        outside.super();
    }
}
