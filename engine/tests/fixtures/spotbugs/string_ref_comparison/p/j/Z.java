package p.j;

public class Z {
    Object[] area;

    public Object full(String key, int slot, Object match) {
        if (match == null) {
            return null;
        }
        int ix = slot << 1;
        match = area[ix];
        if (key.equals(match)) {
            return area[ix + 1];
        }
        if (match != null) {
            for (int i = 0; i < 8; i += 2) {
                match = area[i];
                if ((match == key) || key.equals(match)) {
                    return area[i + 1];
                }
            }
        }
        return null;
    }

    public Object loopOnly(String key) {
        for (int i = 0; i < 8; i += 2) {
            Object match = area[i];
            if ((match == key) || key.equals(match)) {
                return area[i + 1];
            }
        }
        return null;
    }

    public Object noLoop(String key) {
        Object match = area[0];
        if ((match == key) || key.equals(match)) {
            return area[1];
        }
        return null;
    }

    public Object noLoopParam(String key, Object match) {
        if ((match == key) || key.equals(match)) {
            return area[1];
        }
        return null;
    }

    public Object stringLocal(String key) {
        String match = (String) area[0];
        if ((match == key) || key.equals(match)) {
            return area[1];
        }
        return null;
    }

    public Object reversed(String key) {
        Object match = area[0];
        if ((key == match) || key.equals(match)) {
            return area[1];
        }
        return null;
    }

    public Object argReversed(String key) {
        Object match = area[0];
        if ((match == key) || match.equals(key)) {
            return area[1];
        }
        return null;
    }
}
