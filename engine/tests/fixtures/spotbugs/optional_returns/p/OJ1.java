package p; import java.util.*;
public class OJ1 {
Optional<String> c(int x) { return switch (x) { case 1 -> Optional.empty(); default -> switch (x + 1) { case 2 -> Optional.empty(); default -> null; }; }; }
}
