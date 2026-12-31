package v;

import java.util.*;

class Written {
    void locals(List raw, Map<String, List<Integer>> map) {
        var listed = Arrays.<String>asList("a");
        listed.addAll(raw);
        var entries = map;
        entries.put("a", raw);
        var same = listed;
        same.addAll(0, raw);
    }
}
