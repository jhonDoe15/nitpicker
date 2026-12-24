package n;

import java.util.ArrayList;
import java.util.List;

class Z<T> {}

@Deprecated
class Gone {}

class Parameters {
    Z raw;

    <Z> Z id(Z z) {
        return z;
    }

    <Z extends ArrayList<String>> Object cast(Z[] many) {
        Z one = many[0];
        return (Z) one;
    }

    <Gone> Gone kept(Gone gone) {
        return gone;
    }
}

class Holder<Z> {
    Z held;
    List<Z> all;

    class Inner {
        Z kept;
        n.Z full;
    }
}
