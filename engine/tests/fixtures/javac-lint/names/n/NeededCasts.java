package n;

import java.util.ArrayList;
import java.util.EnumMap;
import java.util.EnumSet;
import java.util.List;
import java.util.Map;

class NeededCasts {
    static <T extends List> T load() {
        return null;
    }

    static <T extends Class> T type() {
        return null;
    }

    static <T> T id(T value) {
        return value;
    }

    void needed(int k, boolean f, List raw, Class kind, List<String> names) {
        List<? extends Number> mixed = (List) (f ? raw : new ArrayList<String>());
        List<String> passed = id((List) load());
        EnumSet.noneOf((Class) (f ? kind : String.class));
        Map<String, Object> map = new EnumMap((Class) type());
        List<Integer> chosen = (List) switch (k) { case 1 -> raw; default -> names; };
        List<Integer> other = (List) (f ? names : raw);
    }

    void redundant(boolean f, List raw, Class kind) {
        List<String> plain = (List) raw;
        List<String> same = (List) (f ? raw : null);
        List<String> known = (List) id(raw);
        List<String> loaded = (List) load();
        Object any = (List) (f ? raw : new ArrayList<String>());
        ((List) load()).size();
        Enum.valueOf((Class) kind, "A");
    }
}
