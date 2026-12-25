package p;

import java.io.IOException;
import java.nio.file.FileAlreadyExistsException;
import java.nio.file.Files;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.util.Optional;

class Expected {
    Optional<String> missingFile(Path path) throws IOException {
        try {
            return Optional.of(Files.readString(path));
        } catch (NoSuchFileException e) {
            return Optional.empty();
        }
    }

    void alreadyThere(Path folder) throws IOException {
        try {
            Files.createDirectory(folder);
        } catch (FileAlreadyExistsException e) {
            System.out.println("using " + folder);
        }
    }

    boolean isNumber(String text) {
        try {
            Long.parseLong(text);
            return true;
        } catch (NumberFormatException e) {
            return false;
        }
    }

    boolean hasJson() {
        try {
            Class.forName("com.fasterxml.jackson.databind.ObjectMapper");
            return true;
        } catch (ClassNotFoundException e) {
            return false;
        }
    }

    Class<?> optionalType() {
        try {
            return Class.forName("io.netty.buffer.WrappedCompositeByteBuf");
        } catch (ClassNotFoundException e) {
            return null;
        }
    }

    boolean parsesAndSaves(String text, Path path) {
        try {
            Long number = Long.parseLong(text);
            Files.deleteIfExists(path);
            Files.writeString(path, number.toString());
            return true;
        } catch (NumberFormatException | IOException e) { // swallowed
            return false;
        }
    }

    String readsFile(Path path) {
        try {
            return Files.readString(path);
        } catch (IOException e) { // swallowed
            return "";
        }
    }

    Object createsType(String name) {
        try {
            Class<?> type = Class.forName(name);
            Object made = type.getDeclaredConstructor().newInstance();
            System.setProperty("made", name);
            return made;
        } catch (ReflectiveOperationException e) { // swallowed
            return null;
        }
    }

    void movesOver(Path from, Path to) throws IOException {
        try {
            Files.move(from, to);
        } catch (FileAlreadyExistsException e) { // swallowed
            System.out.println("not moved " + from);
        }
    }
}
