package p;

import java.util.Optional;

class Guards {
    boolean active(String value) {
        return value.isEmpty();
    }

    int filtered(Optional<String> candidate) {
        if (candidate.filter(c -> active(c)).isPresent()) {
            return candidate.get().length();
        }
        if (candidate.map(String::trim).filter(c -> active(c)).isPresent()) {
            return candidate.get().length();
        }
        return 0;
    }

    int exits(Optional<String> candidate) {
        if (candidate.filter(c -> active(c)).isEmpty()) {
            return 0;
        }
        return candidate.get().length();
    }

    int other(Optional<String> candidate, Optional<String> another) {
        if (another.filter(c -> active(c)).isPresent()) {
            return candidate.get().length(); // reported
        }
        if (!candidate.filter(c -> active(c)).isPresent()) {
            return candidate.get().length(); // reported
        }
        return 0;
    }

    int emptied(Optional<String> candidate) {
        if (candidate.filter(c -> active(c)).isEmpty()) {
            return candidate.get().length(); // reported
        }
        return 0;
    }
}
