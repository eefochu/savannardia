//! The command Settings says is on PATH: `savannardia`, which this app has inside it. Ardia's
//! `ardia` isn't installed for it then, which would be a second program to let in.

use std::path::{Path, PathBuf};

use crate::plugins::v3::programs::{LinkState, Request};

const PLUGIN: &str = "cli";
const NAME: &str = "savannardia";
const PROGRAM: &str = "Resources/Savannah/command/bin/savannardia-core";

/// None where the app was built without it or nothing links it, and then Ardia's is installed as before.
pub(crate) fn linked(request: &Request) -> Option<LinkState> {
    if request.id != PLUGIN {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    let bins = [home.join(".local/bin"), "/usr/local/bin".into(), "/usr/bin".into()];
    Some(LinkState::Linked {
        linked: vec![NAME.to_owned()],
        failed: Default::default(),
        bin_dir: found(&exe, &bins)?.display().to_string(),
        version: request.manifest.version.clone(),
    })
}

fn found<'a>(exe: &Path, bins: &'a [PathBuf]) -> Option<&'a PathBuf> {
    exe.ancestors().skip(1).take(2).find(|dir| dir.join(PROGRAM).is_file())?;
    bins.iter().find(|bin| bin.join(NAME).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_named_only_with_both_the_program_and_its_link() {
        let dir = std::env::temp_dir().join(format!("savannah-command-{}", std::process::id()));
        let (exe, bins) = (dir.join("Contents/MacOS/ardia"), [dir.join("none"), dir.join("bin")]);
        let put = |file: PathBuf| {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "").unwrap();
        };
        assert_eq!(found(&exe, &bins), None);
        put(dir.join("Contents").join(PROGRAM));
        assert_eq!(found(&exe, &bins), None);
        put(bins[1].join(NAME));
        assert_eq!(found(&exe, &bins), Some(&bins[1]));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
