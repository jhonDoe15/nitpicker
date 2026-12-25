package shop;

public class ImportFailed extends RuntimeException {
    public ImportFailed(Throwable cause) {
        super(cause);
    }

    public ImportFailed(String message) {
        super(message);
    }
}
