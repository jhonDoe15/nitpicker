package l;

import java.util.List;
import java.util.function.Consumer;

public class Names {
    static final int MAX = 3;

    public void Bad_Method(int Bad_Param, final int okParam) {
        int Bad_Local = Bad_Param + okParam;
        final int ALSO_BAD = Bad_Local;
        Consumer<String> c = (String Weird_Name) -> System.out.println(Weird_Name);
        c.accept(String.valueOf(ALSO_BAD));
    }

    public void goodMethod(List<String> items) {
        for (String item : items) {
            System.out.println(item);
        }
    }

    interface lower_case {
        void run();
    }

    enum colour { RED }

    static class Helper {
        static int twice(int x) {
            return x * 2;
        }
    }

    static class Later extends Unresolved {
        @java.lang.Override
        public void Qualified_override() {
        }

        @Override()
        public void Empty_arguments() {
        }

        public void Not_marked() {
        }
    }
}
