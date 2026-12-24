package n;

import java.util.List;

class WildVars {
    void wild(List<? extends List> rows) {
        var row = rows.get(0);
        row.add("x");
        List<String> back = row;
    }
}
