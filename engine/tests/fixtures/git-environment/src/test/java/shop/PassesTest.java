package shop;

import java.io.File;
import java.nio.file.Path;
import java.util.List;

class PassesTest {
    void reads(File folder, Path dir) throws Exception {
        new ProcessBuilder("git", "status").directory(folder).start();
        new ProcessBuilder("git", "clone", "a", ".").directory(folder).start();
        new ProcessBuilder("git", "-C", dir.toString(), "config", "user.name").start();
        new ProcessBuilder("hg", "init").directory(folder).start();
    }

    void here() throws Exception {
        File root = new File(".");
        new ProcessBuilder("git", "add", ".").start();
        new ProcessBuilder("git", "add", ".").directory(root).start();
        new ProcessBuilder("git", "add", ".").directory(new File(System.getProperty("user.dir"))).start();
        new ProcessBuilder("git", "add", ".").directory(null).start();
    }

    void handedOn(File folder) throws Exception {
        Sandbox.run(new ProcessBuilder("git", "init").directory(folder));
        ProcessBuilder builder = new ProcessBuilder("git", "init").directory(folder);
        Sandbox.clean(builder);
        builder.start();
    }

    ProcessBuilder handedOut(File folder) {
        return new ProcessBuilder("git", "init").directory(folder);
    }

    static void git(File dir, String... args) throws Exception {
        List<String> command = new java.util.ArrayList<>(List.of("git"));
        command.addAll(List.of(args));
        new ProcessBuilder(command).directory(dir).start();
    }

    void callers(File dir) throws Exception {
        git(dir, "log");
        git(dir, "rev-parse", "HEAD");
    }

    static void slots(File dir, String... args) throws Exception {
        String[] command = new String[args.length + 1];
        command[0] = "git";
        System.arraycopy(args, 0, command, 1, args.length);
        new ProcessBuilder(command).directory(dir).start();
    }

    void slotsCallers(File dir) throws Exception {
        slots(dir, "status");
    }
}
