package p;

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings;
import edu.umd.cs.findbugs.annotations.SuppressMatchType;

@SuppressFBWarnings(value = "H", matchType = SuppressMatchType . EXACT)
public class SpacedExact extends Base {
    public static void s() {}
}
