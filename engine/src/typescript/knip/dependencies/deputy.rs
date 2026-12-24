//! knip's `DependencyDeputy` for one workspace: which packages and binaries are referenced and whether the manifest
//! covers them.
use super::manifest::Manifest;
use crate::typescript::knip::follow::handle::IGNORED_RUNTIME;
use crate::typescript::knip::installed::{self, Installed, is_definitely_typed};
use crate::typescript::knip::unused_files::Hand;
use crate::typescript::resolve::is_builtin;
use std::collections::BTreeSet;
use std::path::Path;

/// `IGNORED_GLOBAL_BINARIES` of `constants.ts`.
const GLOBAL_BINARIES: &str = "amplify aws az base64 basename bash bun bundle bunx cargo cat cd chmod chown cksum \
claude clear cmd cmd.exe code code-insiders codesign comm command corepack cp curl cut date defaults deno devtunnel \
df dir dirname docker dotnet echo env exec exit expand export expr factor false find fuser gem getconf gh git grep \
groups gzip head hg id join kill launchctl ln logname ls lsof md5sum mkdir mknod mv nc nice nl node nohup npm nproc \
npx nub nubx open paste pnpm pnpx powershell powershell.exe pr printenv printf ps pulumi pwd python python3 raft rm \
rmdir rsync scp security sed seq set sh sha1sum sha512sum shred shuf sleep sort split ssh stat stty sudo sw_vers sync \
sysctl systemctl tac tar taskkill tee test time timeout tmux tmuxinator touch trap tr true tsort tty uname unexpand \
uniq unzip wc which who whoami xargs xcodebuild xcrun xvfb-run yarn yes zip zsh zstd";

pub(super) fn is_global_binary(name: &str) -> bool {
    GLOBAL_BINARIES.split(' ').any(|binary| binary == name)
}

/// How a package is named: the specifier, whether only its types are used, and whether it resolves to a file (`false`
/// only for an import that does not).
pub(super) struct Reference<'a> {
    pub specifier: &'a str,
    pub type_only: bool,
    pub resolved: bool,
}

pub(super) struct Deputy<'m> {
    manifest: &'m Manifest,
    installed: Installed,
    referenced: BTreeSet<String>,
}

impl<'m> Deputy<'m> {
    pub(super) fn new(dir: &Path, manifest: &'m Manifest) -> Result<Deputy<'m>, Hand> {
        let names = installed::package_names(&manifest.json, false).map_err(|reason| vec![reason])?;
        let installed = installed::read(dir, &names).map_err(|reason| vec![reason])?;
        Ok(Deputy { manifest, installed, referenced: BTreeSet::new() })
    }

    /// `addReferencedDependency`.
    pub(super) fn refer(&mut self, package: &str) {
        self.referenced.insert(package.to_string());
    }

    /// `maybeAddReferencedExternalDependency`: `package` is referenced; `false` when nothing in the manifest covers it.
    pub(super) fn is_listed(&mut self, package: &str, reference: &Reference) -> bool {
        if reference.specifier.starts_with("node:")
            || is_builtin(reference.specifier)
            || IGNORED_RUNTIME.contains(&package)
            || self.manifest.name() == Some(package)
        {
            return true;
        }
        let types = types_package(package).filter(|types| self.manifest.lists(types));
        if let Some(types) = &types
            && !self.installed.typed.contains(package)
        {
            self.refer(types);
        }
        if self.manifest.lists(package) {
            self.refer(package);
            return true;
        }
        if (types.is_some() && reference.type_only) || self.manifest.has_engine(package) {
            return true;
        }
        self.refer(package);
        reference.resolved && self.hosts(package).iter().any(|host| self.manifest.lists(host))
    }

    /// `maybeAddReferencedBinary`: the packages that install `binary` are referenced; `false` when none does and it is
    /// no command knip expects on every machine.
    pub(super) fn has_binary(&mut self, binary: &str) -> bool {
        match self.installed.binaries.get(binary).filter(|packages| !packages.is_empty()) {
            Some(packages) => {
                self.referenced.extend(packages.iter().cloned());
                true
            }
            None => is_global_binary(binary),
        }
    }

    /// `getHostDependenciesFor`: the listed packages that name `package` as a peer.
    fn hosts(&self, package: &str) -> Vec<&str> {
        self.installed.hosts.get(package).into_iter().flatten().map(|host| host.name.as_str()).collect()
    }
}

/// `getDefinitelyTypedFor` for a package that is no `@types` package itself.
fn types_package(package: &str) -> Option<String> {
    if is_definitely_typed(package) {
        return None;
    }
    let name = package.strip_prefix('@').map_or_else(|| package.to_string(), |scoped| scoped.replacen('/', "__", 1));
    Some(format!("@types/{name}"))
}
