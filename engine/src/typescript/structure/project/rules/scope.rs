//! What a `package.json` says about the packages a project uses.
use crate::typescript::resolve::{Json, json_object};
use std::path::Path;

pub const REACT_PACKAGES: &[&str] = &["react"];
pub const ICON_PACKAGES: &[&str] = &[
    "lucide-react",
    "react-icons",
    "@heroicons/react",
    "@mui/icons-material",
    "@tabler/icons-react",
    "@phosphor-icons/react",
    "phosphor-react",
    "@radix-ui/react-icons",
    "@fortawesome/react-fontawesome",
    "@fortawesome/free-solid-svg-icons",
    "@iconify/react",
    "react-feather",
    "@ant-design/icons",
    "@chakra-ui/icons",
    "@primer/octicons-react",
    "@carbon/icons-react",
    "@fluentui/react-icons",
    "@remixicon/react",
    "@mdi/js",
    "@mdi/react",
    "@expo/vector-icons",
    "react-native-vector-icons",
];

pub struct Packages(Option<Json>);

impl Packages {
    /// The packages of the `package.json` in `folder`, none when there is no such file or it holds no object.
    pub fn of(folder: &Path) -> Packages {
        let bytes = std::fs::read(folder.join("package.json")).unwrap_or_default();
        Packages(json_object(&String::from_utf8_lossy(&bytes)))
    }

    fn section(&self, name: &str) -> Option<&Json> {
        self.0.as_ref()?.get(name)
    }

    fn names(&self, section: &str) -> Vec<&str> {
        self.section(section).map_or_default(Json::keys)
    }

    /// The dependencies, then those for development.
    pub fn dependencies(&self) -> Vec<&str> {
        [self.names("dependencies"), self.names("devDependencies")].concat()
    }

    fn is_optional_peer(&self, name: &str) -> bool {
        let settings = self.section("peerDependenciesMeta").and_then(|meta| meta.get(name));
        settings.and_then(|settings| settings.get("optional")) == Some(&Json::Bool(true))
    }

    /// The first of `wanted` that the package works with, in the order its sections name them.
    pub fn first_of(&self, wanted: &[&str]) -> Option<&str> {
        let peers = self.names("peerDependencies");
        let supported = (self.dependencies().into_iter())
            .chain(peers.into_iter().filter(|name| !self.is_optional_peer(name)))
            .chain(self.names("optionalDependencies"));
        supported.into_iter().find(|name| wanted.contains(name))
    }
}
