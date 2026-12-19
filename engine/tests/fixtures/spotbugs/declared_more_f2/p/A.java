package p;
import java.text.*;
import java.time.format.*;
public class A {
    void same() { new SimpleDateFormat("hh:mm"); new SimpleDateFormat("hh:mm"); }
    void sameDiffSinks() { new SimpleDateFormat("hh:mm"); DateTimeFormatter.ofPattern("hh:mm"); }
    void diffSameLine() { new SimpleDateFormat("hh:mm"); new SimpleDateFormat("KK:mm"); }
    void diffLines() {
        new SimpleDateFormat("hh:mm");
        new SimpleDateFormat("KK:mm");
        new SimpleDateFormat("hh:mm");
    }
    void trims() { new SimpleDateFormat(" hh:mm ".trim()); new SimpleDateFormat("HH:MM".toLowerCase()); }
    void folds() { new SimpleDateFormat("hh" + 1); new SimpleDateFormat("hh" + 'x'); }
}
