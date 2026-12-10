package x;

import d.Helper;
import java.util.List;

public class Caller {
    private Helper helper;

    public void all(List<String> ids) {
        for (String id : ids) {
            helper.fetch(id);
        }
    }

    public void allStored(List<String> ids) {
        for (String id : ids) {
            helper.stored(id);
        }
    }

    public int sizes(List<String> ids) {
        int total = 0;
        for (String id : ids) {
            total += helper.size(id);
        }
        return total;
    }
}
