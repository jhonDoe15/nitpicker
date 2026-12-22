package kiln;

import java.util.ArrayList;
import java.util.List;

public class Pallets {
    private static final Integer DEFAULT_HEIGHT = 40;
    private static final Integer SHARED_DEPTH = 7;
    private static final Integer SLOT_DEPTH = 3;

    static class Bin {
        Integer height;
        Long code;
        Object any;
    }

    static void keep(Long code) {
    }

    static Bin pack(String text, Integer height) {
        Bin bin = new Bin();
        bin.height = height;
        Long code = Long.valueOf(text);
        bin.code = code;
        return bin;
    }

    static Bin standard() {
        Bin bin = new Bin();
        bin.height = DEFAULT_HEIGHT;
        return bin;
    }

    static void passed(String text) {
        Long code = Long.valueOf(text);
        keep(code);
    }

    static List<Integer> listed() {
        List<Integer> out = new ArrayList<>();
        out.add(SHARED_DEPTH);
        return out;
    }

    static Bin widened(String text) {
        Bin bin = new Bin();
        Long code = Long.valueOf(text);
        bin.any = code;
        return bin;
    }

    static Long reuse(Long last, String text) {
        Long parsed = Long.valueOf(text);
        last = parsed;
        return last;
    }

    static Integer[] slots(Integer[] into) {
        into[0] = SLOT_DEPTH;
        return into;
    }

    static String named(String text) {
        Long code = Long.valueOf(text);
        return code.toString();
    }
}
