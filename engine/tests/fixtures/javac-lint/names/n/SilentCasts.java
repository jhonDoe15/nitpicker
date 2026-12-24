package n;

import java.util.List;

class SilentCasts {
    void silent(boolean f, List raw, List<String> names, List<Integer> numbers) {
        Object both = (List) (f ? numbers : names); Object one = (List) raw;
        List<String> mixed = (List) (f ? numbers : names);
    }
}
