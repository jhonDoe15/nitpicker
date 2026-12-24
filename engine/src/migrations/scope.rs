pub struct Config {
    pub path: String,
    pub text: String,
}

impl Config {
    pub fn module(&self) -> &str {
        let folder = &self.path[..self.path.rfind('/').map_or(0, |at| at + 1)];
        if folder.starts_with("src/") {
            return "";
        }
        folder.find("/src/").map_or(folder, |at| &folder[..=at])
    }

    pub fn covers(&self, path: &str) -> bool {
        path.starts_with(self.module())
    }
}

pub fn nearest<'a>(
    configs: &'a [Config],
    path: &str,
    wanted: impl Fn(&Config) -> bool,
) -> Vec<&'a Config> {
    let found: Vec<&Config> = configs
        .iter()
        .filter(|config| config.covers(path) && wanted(config))
        .collect();
    let depth = found.iter().map(|config| config.module().len()).max();
    found
        .into_iter()
        .filter(|config| Some(config.module().len()) == depth)
        .collect()
}
