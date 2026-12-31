package p;

import kotlin.jvm.internal.Intrinsics;

public class Compared {
    String password;
    static final String KNOWN = "s3cret";

    void names(String passwort, String xheslox, String secretKey, String passwd, String secret, String token) {
        Intrinsics.areEqual(passwort, "h");
        Intrinsics.areEqual(xheslox, "h");
        Intrinsics.areEqual("h", secretKey);
        Intrinsics.areEqual(passwd, "h");
        Intrinsics.areEqual(secret, "h");
        Intrinsics.areEqual(token, "h");
    }

    void values(String password, String other, String[] pwds) {
        String copy = password;
        Intrinsics.areEqual(copy, "h");
        Intrinsics.areEqual(password.trim(), KNOWN);
        Intrinsics.areEqual(pwds[0], "h");
        Intrinsics.areEqual(password, "");
        Intrinsics.areEqual(password, null);
        Intrinsics.areEqual(password, 12);
        Intrinsics.areEqual(password, other);
        Intrinsics.areEqual(this.password, "h");
        Intrinsics.areEqual(password, "a"); Intrinsics.areEqual(password, "b");
    }

    Object paired(String unknown) {
        Object one = kotlin.TuplesKt.to("db.password", "h");
        Object two = kotlin.TuplesKt.to("xmotdepassex", KNOWN);
        Object three = kotlin.TuplesKt.to("password", "h".toCharArray());
        Object four = kotlin.TuplesKt.to("password", unknown);
        Object five = kotlin.TuplesKt.to("user", "h");
        Object six = kotlin.TuplesKt.to("passwd", "h");
        return new kotlin.Pair<>("password", "h");
    }
}
