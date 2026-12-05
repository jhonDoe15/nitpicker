package p;

public class Owner {
    private Dto dto;

    public Owner(Dto dto) {
        this.dto = dto;
    }

    public Dto getDto() {
        return dto;
    }

    public int value() {
        Dto d = Dto.maybe();
        return d.getX();
    }

    public void ignore() {
        Dto.maybe();
    }
}
