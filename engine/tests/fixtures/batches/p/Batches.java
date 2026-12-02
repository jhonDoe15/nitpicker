package p;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.stream.Collectors;

public class Batches {
    private final List<Path> modules = List.of();

    // Reported: the method reference reaches a helper that rethrows a read failure unchecked.
    public List<String> methodReference(List<Path> files) {
        return files.stream().map(this::read).toList();
    }

    // Reported: the lambda calls the helper, and the stream is collected.
    public List<String> lambda() {
        return modules.stream().map(module -> read(module)).collect(Collectors.toList());
    }

    // Reported: forEach stops at the first failing input.
    public void each(List<Path> paths) {
        paths.forEach(this::read);
    }

    // Reported: a helper that throws on an unmatched value.
    public List<Integer> unmatched(List<String> projects) {
        return projects.stream().map(this::kind).toList();
    }

    // Not reported: the helper returns a result per input instead of rethrowing.
    public List<String> safe(List<Path> files) {
        return files.stream().map(this::readOrEmpty).toList();
    }

    // Not reported: the failure is caught around the whole batch by the caller.
    public List<String> guarded(List<Path> files) {
        try {
            return files.stream().map(this::read).toList();
        } catch (UncheckedIOException e) {
            return List.of();
        }
    }

    // Not reported: the inputs are not a list of independent files, paths or modules.
    public List<String> others(List<Path> names) {
        return names.stream().map(this::read).toList();
    }

    // Not reported: the result is not collected.
    public long count(List<Path> files) {
        return files.stream().map(this::read).count();
    }

    // Not reported: the helper is in another class.
    public List<String> elsewhere(List<Path> files) {
        return files.stream().map(Other::read).toList();
    }

    private String read(Path module) {
        try {
            return Files.readString(module);
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    private String readOrEmpty(Path module) {
        try {
            return Files.readString(module);
        } catch (IOException e) {
            return "";
        }
    }

    private int kind(String project) {
        return switch (project) {
            case "a" -> 1;
            default -> throw new IllegalArgumentException(project);
        };
    }

    static final class Other {
        static String read(Path path) {
            try {
                return Files.readString(path);
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
        }
    }
}
