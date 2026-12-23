public class SideDoor extends Door {
    private final Door main = new Door();

    @Override
    void admit(String name) {
        main.admit(name);
    }
}
