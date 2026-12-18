package kiln;

import java.util.HashMap;
import java.util.Map;

public class Racks {
    static class Tray {
        String tag = "";
    }

    private final Map<String, Tray> trays = new HashMap<>();

    void retag(String key, String tag) {
        Tray tray = trays.get(key);
        tray.tag = tag;
    }

    void retagIf(String key, String tag, boolean known) {
        Tray tray = trays.get(key);
        if (known) {
            tray.tag = tag;
        }
    }

    void retagChecked(String key, String tag) {
        if (trays.containsKey(key)) {
            Tray tray = trays.get(key);
            tray.tag = tag;
        }
    }

    void retagAll(String tag) {
        for (String key : trays.keySet()) {
            Tray tray = trays.get(key);
            tray.tag = tag;
        }
    }

    void retagNull(String key, String tag) {
        Tray tray = trays.get(key);
        if (tray != null) {
            tray.tag = tag;
        }
    }

    void direct(String key, String tag) {
        trays.get(key).tag = tag;
    }

    String label(String key) {
        Tray tray = trays.get(key);
        return tray.tag.trim();
    }
}
