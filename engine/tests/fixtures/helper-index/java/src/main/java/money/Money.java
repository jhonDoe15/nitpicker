package money;
import java.math.BigDecimal;
import java.math.RoundingMode;
public class Money {
  public static BigDecimal cents(BigDecimal v) { return v.setScale(2, RoundingMode.HALF_UP); }
}
