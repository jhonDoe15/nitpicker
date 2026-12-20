package fx;
import java.util.*;
public record Records(Date when, Calendar cal, String fine) {
  public Records { new Date(); }
  Date twice() { return when; }
}
