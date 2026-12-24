package shop;

import java.io.File;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import java.util.stream.Stream;

class WritesElsewhereTest {
    void direct(Path dir, File folder) throws Exception {
        new ProcessBuilder("git", "init", "-q").directory(dir.toFile()).start().waitFor();
        new ProcessBuilder(List.of("git", "add", ".")).directory(folder).inheritIO().start();
        new ProcessBuilder(new String[] {"git", "tag", "v1"}).directory(folder).start();
        new ProcessBuilder("git", "-C", dir.toString(), "commit", "-m", "x").start();
        new ProcessBuilder("git", "init", dir.toString()).start();
        new ProcessBuilder("sh", "-c", "git init && git add .").directory(folder).start();
    }

    void inSteps(File folder) throws Exception {
        ProcessBuilder builder = new ProcessBuilder("git", "commit", "-m", "x");
        builder.directory(folder);
        builder.environment().put("GIT_AUTHOR_NAME", "a");
        Map<String, String> environment = builder.environment();
        environment.put("LANG", "C");
        builder.start();
    }

    static String git(Path dir, String... args) throws Exception {
        List<String> command = new ArrayList<>(List.of("git", "-c", "user.name=a"));
        command.addAll(List.of(args));
        Process process = new ProcessBuilder(command).directory(dir.toFile()).start();
        return new String(process.getInputStream().readAllBytes());
    }

    static void collected(Path dir, String... args) throws Exception {
        List<String> command = new ArrayList<>();
        command.add("git");
        Collections.addAll(command, args);
        ProcessBuilder builder = new ProcessBuilder(command);
        builder.directory(dir.toFile());
        run(builder);
    }

    static void run(ProcessBuilder builder) throws Exception {
        builder.start();
    }

    static void streamed(Path dir, String... args) throws Exception {
        new ProcessBuilder(Stream.concat(Stream.of("git"), Arrays.stream(args)).toList())
                .directory(dir.toFile()).start();
    }

    static void any(File dir, String... command) throws Exception {
        new ProcessBuilder(command).directory(dir).start();
    }

    void callers(Path dir) throws Exception {
        git(dir, "log");
        git(dir, "add", ".");
        collected(dir, "init");
        streamed(dir, "init");
        any(dir.toFile(), "ls");
        any(dir.toFile(), "git", "config", "user.name", "a");
    }

    static void slots(File dir, String... args) throws Exception {
        String[] command = new String[args.length + 1];
        command[0] = "git";
        System.arraycopy(args, 0, command, 1, args.length);
        new ProcessBuilder(command).directory(dir).start();
    }

    void slotsCallers(File dir) throws Exception {
        slots(dir, "status");
        slots(dir, "commit", "-m", "x");
    }
}
