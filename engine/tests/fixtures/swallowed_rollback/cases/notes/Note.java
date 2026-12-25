package notes;

public class Note {
    private String id;
    private String text;

    public Note(String text) {
        this.text = text;
    }

    public String getId() {
        return id;
    }

    public String getText() {
        return text;
    }
}
