//! The command Settings says is on PATH: `savannardia`, which this app has inside it. Ardia's
//! `ardia` isn't installed for it then, which would be a second program to let in, and one that
//! an earlier version of this app installed goes. What Ardia runs after an update runs with ours.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::plugins::after_update::{self, Ended, NotStarted};
use crate::plugins::programs::{self, Places};
use crate::plugins::v3::programs::{LinkState, Request};

const PLUGIN: &str = "cli";
const NAME: &str = "savannardia";
const COMMAND: &str = "Resources/Savannah/command";
const PROGRAM: &str = "bin/savannardia-core";
/// Which build of the command has told the coding agents about itself, in the data folder.
const TOLD: &str = "savannah-command";

/// None where the app was built without it or nothing links it, and then Ardia's is installed as before.
pub(crate) fn linked(request: &Request, data: &Path, places: Result<Places, String>) -> Option<LinkState> {
    if request.id != PLUGIN {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    let bins = [home.join(".local/bin"), "/usr/local/bin".into(), "/usr/bin".into()];
    let (command, bin) = found(&exe, &bins)?;
    if let Ok(places) = places {
        put_away(&places);
        tell_agents(request, data, &places, command);
    }
    Some(LinkState::Linked {
        linked: vec![NAME.to_owned()],
        failed: Default::default(),
        bin_dir: bin.display().to_string(),
        version: request.manifest.version.clone(),
    })
}

fn found<'a>(exe: &Path, bins: &'a [PathBuf]) -> Option<(PathBuf, &'a PathBuf)> {
    let command = exe.ancestors().skip(1).take(2).map(|dir| dir.join(COMMAND));
    let command = command.into_iter().find(|command| command.join(PROGRAM).is_file())?;
    Some((command, bins.iter().find(|bin| bin.join(NAME).is_file())?))
}

/// Takes away the `ardia` an earlier version put in this app's own folder and linked from there.
/// A link of Ardia's, or of anyone else, leads elsewhere and stays.
fn put_away(places: &Places) {
    if places.plugin_store(PLUGIN).exists() {
        programs::withdraw(PLUGIN, places, false);
    }
}

/// Runs what the plugin has run after an update, such as giving coding agents the skill, once for each build.
fn tell_agents(request: &Request, data: &Path, places: &Places, command: PathBuf) {
    static TELLING: AtomicBool = AtomicBool::new(false);
    let Ok(build) = std::fs::read_to_string(command.join("BUILD")) else {
        return;
    };
    let told = data.join(TOLD);
    if std::fs::read_to_string(&told).is_ok_and(|told| told == build) || TELLING.swap(true, Ordering::AcqRel) {
        return;
    }
    let programs = &request.manifest.contributions.programs;
    let steps: Vec<_> = programs.iter().flat_map(|program| program.after_update.clone()).collect();
    let mut environment = after_update::child_environment(places, data, None);
    // Without it the command would look for a stock Ardia's.
    if !environment.iter().any(|(key, _)| key == "ARDIA_DATA_DIR") {
        environment.push(("ARDIA_DATA_DIR".to_owned(), data.display().to_string()));
    }
    let started = std::thread::Builder::new().name("savannah-command".into()).spawn(move || {
        if run(&command.join("bin/ardia"), &steps, &environment) {
            let _ = std::fs::write(told, build);
        }
        TELLING.store(false, Ordering::Release);
    });
    if started.is_err() {
        TELLING.store(false, Ordering::Release);
    }
}

/// Whether every step went well. One that fails doesn't keep the next from running, but quitting does.
fn run(program: &Path, steps: &[Vec<String>], environment: &[(String, String)]) -> bool {
    let runs = after_update::runs();
    let mut well = true;
    for step in steps {
        let ended = match runs.spawn(program, step, environment, &std::env::temp_dir()) {
            Ok(child) => runs.wait(child, after_update::STEP_DEADLINE, after_update::STEP_GRACE),
            Err(NotStarted::Quitting) => Ended::Interrupted,
            Err(NotStarted::Failed) => Ended::Failed,
        };
        match ended {
            Ended::Interrupted => return false,
            ended => well &= ended == Ended::Code(0),
        }
    }
    well
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("savannah-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    #[test]
    fn it_is_named_only_with_both_the_program_and_its_link() {
        let dir = folder("command");
        let (exe, bins) = (dir.join("Contents/MacOS/ardia"), [dir.join("none"), dir.join("bin")]);
        let put = |file: PathBuf| {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "").unwrap();
        };
        assert_eq!(found(&exe, &bins), None);
        let command = dir.join("Contents").join(COMMAND);
        put(command.join(PROGRAM));
        assert_eq!(found(&exe, &bins), None);
        put(bins[1].join(NAME));
        assert_eq!(found(&exe, &bins), Some((command, &bins[1])));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn an_earlier_ardia_of_ours_goes_and_anyone_elses_stays() {
        use std::os::unix::fs::symlink;
        let dir = folder("earlier");
        let ours = Places::new(dir.join("ours/ProgramsV3"), dir.join("bin"));
        let theirs = dir.join("theirs/ProgramsV3");
        std::fs::create_dir_all(&ours.bin_dir).unwrap();
        for store in [&ours.store, &theirs] {
            std::fs::create_dir_all(store.join("cli/0.11.0-a/bin")).unwrap();
            std::fs::write(store.join("cli/0.11.0-a/bin/ardia"), "").unwrap();
            symlink("0.11.0-a", store.join("cli/current")).unwrap();
        }
        let link = ours.bin_dir.join("ardia");
        symlink(theirs.join("cli/current/bin/ardia"), &link).unwrap();
        put_away(&ours);
        assert!(link.is_file(), "Ardia's own link");
        assert!(!ours.store.join("cli/current").exists());

        std::fs::remove_file(&link).unwrap();
        symlink("0.11.0-a", ours.store.join("cli/current")).unwrap();
        symlink(ours.store.join("cli/current/bin/ardia"), &link).unwrap();
        put_away(&ours);
        assert!(link.symlink_metadata().is_err(), "the one that led into our folder");
        assert!(theirs.join("cli/current/bin/ardia").is_file());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn every_step_runs_and_one_that_fails_is_run_again_another_time() {
        use std::os::unix::fs::PermissionsExt;
        let dir = folder("steps");
        let program = dir.join("ardia");
        std::fs::write(&program, "#!/bin/sh\necho \"$1 $WHERE\" >>\"$WHERE/ran\"\n[ \"$1\" != fail ]\n").unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let steps = |names: &[&str]| names.iter().map(|name| vec![name.to_string()]).collect::<Vec<_>>();
        let at = [("WHERE".to_owned(), dir.display().to_string())];
        assert!(!run(&program, &steps(&["fail", "after"]), &at));
        assert!(run(&program, &steps(&["one"]), &at));
        let ran = std::fs::read_to_string(dir.join("ran")).unwrap();
        assert_eq!(ran.split_whitespace().step_by(2).collect::<Vec<_>>(), ["fail", "after", "one"]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
