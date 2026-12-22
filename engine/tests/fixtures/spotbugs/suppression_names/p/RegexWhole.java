package p;

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings;
import edu.umd.cs.findbugs.annotations.SuppressMatchType;

@SuppressFBWarnings(value = "HSM_.*", matchType = SuppressMatchType.REGEX)
public class RegexWhole extends Base {
    public static void s() {}
}
