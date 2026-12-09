import android.R;
import android.R.string;

class Strings {
  int[] all() {
    return new int[] {
      android.R.string.yes,
      android.R.string.no,
      R.string.yes,
      string.no,
      android.R.string.ok,
      android.R.string.copy,
      R.drawable.yes,
      R . string . yes,
      R.string./* gap */no,
      (R.string.yes),
    };
  }

  @SuppressWarnings("MislabeledAndroidString")
  int quiet() {
    return R.string.yes;
  }

  int instance(R.string strings) {
    return strings.no;
  }

  static class Local {
    static final int yes = 2;
  }

  int local() {
    return Local.yes;
  }
}
