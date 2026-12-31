package p;

import org.apache.commons.io.FilenameUtils;

public class Uploads {
    public String name(org.apache.commons.fileupload.FileItem item) {
        return item.getName();
    }

    public String wicket(org.apache.wicket.util.upload.FileItem item) {
        return item.getName();
    }

    public String base(String path) {
        return FilenameUtils.getName(path);
    }

    public String extension(String path) {
        return FilenameUtils.getExtension(FilenameUtils.normalize(path));
    }
}
