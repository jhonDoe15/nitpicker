package kiln;

import java.util.ArrayList;
import java.util.List;

public class Cells {
    public String parts;

    List<String> all() {
        List<String> out = new ArrayList<>();
        if (parts != null && !parts.isEmpty()) {
            String[] parts = this.parts.split(",");
            for (String part : parts) {
                out.add(part);
            }
        }
        return out;
    }

    int width() {
        int total = 0;
        for (String range : parts.split(",")) {
            String[] parts = range.split("-");
            Integer from = Integer.valueOf(parts[0]);
            Integer to = Integer.valueOf(parts[1]);
            total += to - from;
        }
        return total;
    }

    int count() {
        String[] items = parts.split(";");
        return items.length;
    }
}
