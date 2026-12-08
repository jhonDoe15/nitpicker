package l;

public class Shapes {
    private final int size = 4;
    private int once;

    public Shapes() {
    }

    int area() {
        once = size * size;
        return once;
    }

    int local() {
        int result = area() + 1;
        return result;
    }

    void early(boolean flag) {
        if (flag) {
            System.out.println(flag);
            return;
        }
        return;
    }

    static class OnlyPrivate {
        private OnlyPrivate() {
        }
    }

    static class Utility {
        static void a() {
        }

        static void b() {
        }
    }

    static class Base {
        protected Object value() {
            return null;
        }

        public String name(String s) {
            return s;
        }
    }

    static class Child extends Base {
        @Override
        protected Object value() {
            return super.value();
        }

        @Override
        public String name(String s) {
            return super.name(s);
        }
    }
}
