package p;

public class QuietAuditor implements Auditor {
    @Override
    public void audit(String text) {
        System.out.println(text);
    }
}
