package p;

import static java.nio.file.attribute.PosixFilePermission.OTHERS_EXECUTE;
import static java.nio.file.attribute.PosixFilePermission.OTHERS_WRITE;

import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermission;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.HashSet;
import java.util.Set;

public class Permissions {
    public void others(Path path) throws Exception {
        Set<PosixFilePermission> set = new HashSet<>();
        set.add(PosixFilePermission.OTHERS_READ);
        set.add(PosixFilePermission.GROUP_READ);
        Files.setPosixFilePermissions(path, set);
    }

    public void kept(Set<PosixFilePermission> set) {
        set.add(PosixFilePermission.OTHERS_WRITE);
    }

    public void text() {
        PosixFilePermissions.fromString("rwxr-xr--");
        PosixFilePermissions.fromString("rwxr-x---");
    }

    public void command(String other) throws Exception {
        Runtime.getRuntime().exec("chmod -R 777 /tmp/a");
        Runtime.getRuntime().exec("chmod 755 /tmp/a");
        Runtime.getRuntime().exec(other);
    }

    static String mode = "chmod 777 /tmp/b";

    public void field() throws Exception {
        Runtime.getRuntime().exec(mode);
    }

    public void imported(Path path) throws Exception {
        Files.setPosixFilePermissions(path, java.util.EnumSet.of(OTHERS_WRITE,
                OTHERS_EXECUTE));
    }

    public void unknown(String text) {
        System.out.println("x");
        PosixFilePermissions.fromString(text);
    }
}
