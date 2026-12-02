package p;

import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.Objects;

class H {
    private String storedHash = "x";

    boolean parameter(String hash, String other) {
        return hash.equals(other);
    }

    boolean argument(String candidate, String md5) {
        return candidate.equals(md5);
    }

    boolean kept(String sha256, String other) {
        String lower = sha256.trim().toLowerCase();
        return other.equals(lower);
    }

    boolean namedStore(String raw, String other) {
        String digestText = raw;
        return digestText.equals(other);
    }

    boolean bytes(byte[] digest, byte[] other) {
        return Arrays.equals(digest, other);
    }

    boolean builder(String hash, String other) {
        StringBuilder out = new StringBuilder();
        out.append(hash);
        return out.toString().equals(other);
    }

    boolean viaMethod(String hash, String other) {
        return clean(hash).equals(other);
    }

    private String clean(String value) {
        return value.substring(1);
    }

    boolean sameLine(String hash, String a, String b) {
        return hash.equals(a) || hash.equals(b);
    }

    boolean ignoreCase(String hash, String other) {
        return hash.equalsIgnoreCase(other);
    }

    boolean contentEquals(String hash, String other) {
        return hash.contentEquals(other) || Objects.equals(hash, other) || hash.compareTo(other) == 0;
    }

    boolean constantTime(byte[] hash, byte[] other) {
        return MessageDigest.isEqual(hash, other);
    }

    boolean dropped(String hash, String other) {
        String again = hash.strip();
        String text = new String(hash.getBytes(StandardCharsets.UTF_8), StandardCharsets.UTF_8);
        return again.equals(other) || text.equals(other) || hash.repeat(2).equals(other);
    }

    boolean field(String other) {
        return storedHash.equals(other);
    }

    boolean constant(String other) {
        String hash = "abc";
        return hash.equals(other);
    }

    boolean names(String shared, String shadow, String other) {
        return shared.equals(other) || shadow.equals(other);
    }

    boolean caught(String other) {
        try {
            return other.isEmpty();
        } catch (RuntimeException hashError) {
            return hashError.getMessage().equals(other);
        }
    }

    boolean lambda(String hash, String other) {
        Runnable check = () -> hash.equals(other);
        check.run();
        return true;
    }
}
