package shop;

public class InvalidItem extends RuntimeException {
    public InvalidItem(String message) {
        super(message);
    }
}
