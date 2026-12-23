package p;

import java.util.Map;
import java.util.UUID;

class Keys {
    enum Region { NORTH, SOUTH }

    void safeLocals(Map<String, String> cache, Region region, long tenantId, UUID id) {
        String where = region.name();
        String tenant = String.valueOf(tenantId);
        String owned = id.toString();
        cache.get(where + ":" + tenant);
        cache.get(String.join(":", where, owned));
    }

    void shadowed(Map<String, String> cache, Region region, String part) {
        java.util.function.BiConsumer<String, String> add = (left, right) -> cache.put(left + ":" + right, right); // reported
        String left = region.name();
        if (region == null) {
            String part2 = region.name();
        } else {
            cache.put(part + ":" + left.trim(), part); // reported
        }
    }

    void freeText(Map<String, String> cache, String area, String zone, long tenantId) {
        String tenant = String.valueOf(tenantId);
        cache.get(area + ":" + zone); // reported
        String typed = area;
        cache.get(typed + ":" + area); // reported
        String changed = String.valueOf(tenantId);
        changed = zone;
        cache.get(changed + ":" + area); // reported
    }
}
