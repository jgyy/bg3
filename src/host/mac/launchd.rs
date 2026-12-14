//! The bot's service on macOS: a launchd agent of the user's login session.
//!
//! The agent's definition (`launchd/bg3bot.plist`, kept inside the program) runs the bot's own executable with the
//! options `run` was given. It is kept in the bot's state folder and handed to launchd for this login alone
//! (`launchctl bootstrap gui/UID`): the bot then outlives the terminal it was started from, and launchd starts it
//! again when it dies. `service enable` also puts the definition in `~/Library/LaunchAgents`, from where launchd
//! starts it at every login. The game runs in a session of its own (see [`super::game`]), so stopping or restarting
//! the bot leaves the game running.
//!
//! **Where the bot runs from.** macOS asks the user, at every start of a program that is new to it, whether it may read
//! the Documents folder (and Desktop, Downloads ...) when the program stands in one: a rebuilt `target/release/bg3bot` is
//! new each time, and the question waits on screen, the bot and the game not started, for as long as nobody answers.
//! So the agent never runs the bot where it was built: a copy of the program and of the bridge library beside it is
//! kept in `bin/` of the state folder ([`stage`], made again at every install and restart, where the bytes differ), and
//! the agent's definition names that copy. The state folder is in `~/Library/Application Support`, which asks nothing.
//!
//! launchd keeps no journal: what the bot writes besides its own log goes to `service.log` in its state folder
//! (begun afresh each time the agent is started), and `service logs` follows the bot's own `bot.log`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use super::signing;
use crate::host::launch;
use crate::host::service::{ServiceAction, ServiceError};

/// The agent's label.
pub const UNIT: &str = "bg3bot";
/// What the service is, for what the bot tells the user.
pub const KIND: &str = "launchd agent";
/// What the service needs, for the error that tells its manager is missing.
pub const NEEDS: &str = "launchd (a logged-in macOS desktop)";

/// The agent's definition, with `@LABEL@`, `@ARGUMENTS@` (the bot's command line) and `@OUTPUT@` (where its output
/// goes) to fill in.
const TEMPLATE: &str = include_str!("../../../launchd/bg3bot.plist");
/// How long an agent told to stop is waited for (its `ExitTimeOut`, and a little).
const STOP_TIMEOUT: Duration = Duration::from_secs(130);

/// Escapes text for the definition's XML.
fn xml(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The definition of the agent that runs the bot at `exe` with `args`, its output going to `output`.
pub fn agent_text(exe: &Path, args: &[String], output: &Path) -> String {
    let words: Vec<String> = std::iter::once(exe.to_string_lossy().into_owned()).chain(args.iter().cloned()).map(|w| format!("        <string>{}</string>", xml(&w))).collect();
    TEMPLATE.replace("@LABEL@", UNIT).replace("@ARGUMENTS@", &words.join("\n")).replace("@OUTPUT@", &xml(&output.to_string_lossy()))
}

/// Where the definition is kept (the bot's state folder).
pub fn agent_path(state_dir: &Path) -> PathBuf {
    state_dir.join(format!("{UNIT}.plist"))
}

/// Where the definition is put to start the bot at every login (`~/Library/LaunchAgents/bg3bot.plist`).
pub fn login_path() -> PathBuf {
    crate::base::home().join("Library/LaunchAgents").join(format!("{UNIT}.plist"))
}

/// The user's login session, as launchd names it.
fn domain() -> String {
    // SAFETY: getuid takes nothing and cannot fail.
    format!("gui/{}", unsafe { libc::getuid() })
}

/// The agent, as launchd names it.
fn target() -> String {
    format!("{}/{UNIT}", domain())
}

/// Runs `launchctl WORDS`: its exit code and what it wrote.
fn launchctl(words: &[&str]) -> Result<(i32, String), ServiceError> {
    match Command::new("launchctl").args(words).output() {
        Ok(out) => Ok((out.status.code().unwrap_or(1), String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(ServiceError::NoManager("launchctl".to_string())),
        Err(e) => Err(ServiceError::Run(format!("launchctl {}", words.join(" ")), e)),
    }
}

/// Runs `launchctl WORDS`, which must succeed.
fn launchctl_ok(words: &[&str]) -> Result<(), ServiceError> {
    match launchctl(words)? {
        (0, _) => Ok(()),
        (code, said) => {
            eprint!("{said}");
            Err(ServiceError::Failed(format!("launchctl {}", words.join(" ")), code))
        }
    }
}

/// What launchd knows of the agent: whether it runs and its pid, read from `launchctl print` (None: launchd has no
/// such agent now).
fn state() -> Option<(bool, Option<i32>)> {
    let (code, said) = launchctl(&["print", &target()]).ok()?;
    (code == 0).then(|| parse_state(&said))
}

/// Whether the agent runs, and its pid, in what `launchctl print` writes of it.
fn parse_state(printed: &str) -> (bool, Option<i32>) {
    let field = |name: &str| printed.lines().map(str::trim).find_map(|l| l.strip_prefix(name)?.trim_start().strip_prefix('=').map(|v| v.trim().to_string()));
    (field("state").as_deref() == Some("running"), field("pid").and_then(|p| p.parse().ok()))
}

/// Whether the service runs now.
pub fn active() -> bool {
    state().is_some_and(|(running, _)| running)
}

/// Copies `from` to `to` where `to` is not the same bytes: by a file of its own put in place (a program overwritten while it
/// runs is killed by the system, as its signature no longer fits what is mapped); whether it was copied.
fn copy_if_changed(from: &Path, to: &Path) -> std::io::Result<bool> {
    let bytes = std::fs::read(from)?;
    if std::fs::read(to).ok().as_deref() == Some(bytes.as_slice()) {
        return Ok(false);
    }
    let tmp = to.with_extension("new");
    std::fs::write(&tmp, &bytes)?;
    std::fs::set_permissions(&tmp, std::fs::metadata(from)?.permissions())?;
    std::fs::rename(&tmp, to)?;
    Ok(true)
}

/// The copy of this program the agent runs, and of the bridge library beside it, kept in `bin/` of `state_dir` (see the
/// module's note: no question of the system waits on a program that stands in the Documents folder); made again where
/// the bytes differ. This program's own place where it already stands there.
pub fn stage(state_dir: &Path) -> Result<PathBuf, ServiceError> {
    let exe = std::env::current_exe().map_err(ServiceError::NoExe)?;
    let bin = state_dir.join("bin");
    if exe.parent() == Some(bin.as_path()) {
        return Ok(exe);
    }
    let dest = bin.join(exe.file_name().unwrap_or_default());
    stage_program(&exe, &dest, state_dir).map_err(|e| ServiceError::Write(dest.clone(), e))?;
    let bridge = launch::default_bridge();
    if bridge.exists() {
        let to = bin.join(bridge.file_name().unwrap_or_default());
        copy_if_changed(&bridge, &to).map_err(|e| ServiceError::Write(to.clone(), e))?;
    }
    Ok(dest)
}

/// Makes the copy of the program at `to` from the one at `from` where it is not a copy of it already (known by a stamp
/// of the bytes beside it: the copy is signed, and so is no longer the same bytes), signed with the certificate of the
/// state folder ([`signing`]) before it is put in place; whether it was made. A program that could not be signed is put
/// in place as it is, with what went wrong told.
fn stage_program(from: &Path, to: &Path, state_dir: &Path) -> std::io::Result<bool> {
    use std::hash::{Hash, Hasher};
    std::fs::create_dir_all(state_dir.join("bin"))?;
    let bytes = std::fs::read(from)?;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    let (stamp, want) = (to.with_extension("stamp"), format!("{:016x}", hasher.finish()));
    if to.exists() && std::fs::read_to_string(&stamp).ok().as_deref() == Some(want.as_str()) {
        return Ok(false);
    }
    let tmp = to.with_extension("new");
    std::fs::write(&tmp, &bytes)?;
    std::fs::set_permissions(&tmp, std::fs::metadata(from)?.permissions())?;
    if let Err(why) = signing::sign(state_dir, &tmp) {
        eprintln!("bg3bot: the program is run unsigned ({why}): the system asks again, after a rebuild, whether it may read the Documents folder");
    }
    std::fs::rename(&tmp, to)?;
    std::fs::write(&stamp, want)?;
    Ok(true)
}

/// Makes the definition at `path` run the program at `exe` (it ran another where it was written by an earlier bot).
fn point_at(path: &Path, exe: &Path) -> Result<(), ServiceError> {
    let Ok(text) = std::fs::read_to_string(path) else { return Ok(()) };
    let Some(array) = text.find("<key>ProgramArguments</key>") else { return Ok(()) };
    let Some(open) = text[array..].find("<string>").map(|i| array + i + "<string>".len()) else { return Ok(()) };
    let Some(close) = text[open..].find("</string>").map(|i| open + i) else { return Ok(()) };
    let new = xml(&exe.to_string_lossy());
    if text[open..close] == new {
        return Ok(());
    }
    std::fs::write(path, format!("{}{new}{}", &text[..open], &text[close..])).map_err(|e| ServiceError::Write(path.to_path_buf(), e))
}

/// Has the program the agent runs be this one's copy in the state folder, made now: for every definition kept.
fn refresh(state_dir: &Path) -> Result<(), ServiceError> {
    let exe = stage(state_dir)?;
    for path in [login_path(), agent_path(state_dir)].iter().filter(|p| p.exists()) {
        point_at(path, &exe)?;
    }
    Ok(())
}

/// Writes the definition of the agent that runs this program with `args` (the words after `bg3bot`), for the bot
/// that keeps its state in `state_dir`. A copy kept for every login follows it.
pub fn install(args: &[String], state_dir: &Path) -> Result<PathBuf, ServiceError> {
    let exe = stage(state_dir)?;
    let text = agent_text(&exe, args, &state_dir.join("service.log"));
    let write = |path: &Path| -> Result<(), ServiceError> {
        if std::fs::read_to_string(path).ok().as_deref() == Some(text.as_str()) {
            return Ok(());
        }
        let written = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(path, &text));
        written.map_err(|e| ServiceError::Write(path.to_path_buf(), e))
    };
    let path = agent_path(state_dir);
    write(&path)?;
    if login_path().exists() {
        write(&login_path())?;
    }
    Ok(path)
}

/// The definition launchd is to be handed: the one kept for every login where there is one, else the one in
/// `state_dir`, else the one of the bot's usual state folder.
fn installed(state_dir: &Path) -> Option<PathBuf> {
    [login_path(), agent_path(state_dir), agent_path(&crate::base::default_state_dir())].into_iter().find(|p| p.exists())
}

/// Takes the agent away from launchd (which stops the bot) and waits until it is gone; whether launchd had it.
fn unload() -> Result<bool, ServiceError> {
    if state().is_none() {
        return Ok(false);
    }
    // (Told to go, the bot finishes the request it is in first: launchd answers before it is gone.)
    let _ = launchctl(&["bootout", &target()])?;
    let asked = Instant::now();
    while state().is_some() && asked.elapsed() < STOP_TIMEOUT {
        std::thread::sleep(Duration::from_millis(250));
    }
    Ok(true)
}

/// Hands launchd the definition at `path`, which starts the bot.
fn load(path: &Path) -> Result<(), ServiceError> {
    // (The agent's own output is begun afresh: nothing rotates it.)
    if let Some(output) = std::fs::read_to_string(path).ok().and_then(|text| output_of(&text)) {
        let _ = std::fs::write(output, "");
    }
    launchctl_ok(&["bootstrap", &domain(), &path.to_string_lossy()])
}

/// Where the agent defined by `text` sends its output.
fn output_of(text: &str) -> Option<PathBuf> {
    let rest = text.split("<key>StandardOutPath</key>").nth(1)?;
    let path = rest.split("<string>").nth(1)?.split("</string>").next()?;
    Some(PathBuf::from(path.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")))
}

/// Starts the service, or stops it and starts it again: with the definition as it is installed now for the bot that
/// keeps its state in `state_dir`.
pub fn restart(state_dir: &Path) -> Result<(), ServiceError> {
    refresh(state_dir)?;
    unload()?;
    let path = installed(state_dir).ok_or_else(|| ServiceError::Write(agent_path(state_dir), std::io::ErrorKind::NotFound.into()))?;
    load(&path)
}

/// Stops the service.
pub fn stop() -> Result<(), ServiceError> {
    unload().map(|_| ())
}

/// Does what `bg3bot service <action>` asks, for the bot that keeps its state in `state_dir`.
pub fn act(action: ServiceAction, state_dir: &Path) -> Result<i32, ServiceError> {
    // (A definition there is, or the bot with its default options; running the program staged in the state folder, as it is now.)
    let definition = |state_dir: &Path| -> Result<PathBuf, ServiceError> {
        refresh(state_dir)?;
        match installed(state_dir) {
            Some(path) => Ok(path),
            None => {
                let path = install(&default_words(state_dir), state_dir)?;
                println!("Installed {}", path.display());
                Ok(path)
            }
        }
    };
    match action {
        ServiceAction::Install => {
            let path = install(&default_words(state_dir), state_dir)?;
            println!("Installed {}", path.display());
            println!("Start it with: bg3bot service start (and at every login with: bg3bot service enable)");
        }
        ServiceAction::Uninstall => {
            unload()?;
            let mut removed = false;
            for path in [login_path(), agent_path(state_dir)].into_iter().filter(|p| p.exists()) {
                std::fs::remove_file(&path).map_err(|e| ServiceError::Write(path.clone(), e))?;
                println!("Removed {} (the game, if it runs, keeps running: `bg3bot stop` stops it).", path.display());
                removed = true;
            }
            if !removed {
                println!("The service is not installed.");
            }
        }
        ServiceAction::Logs => {
            let log = state_dir.join("bot.log");
            return match Command::new("tail").args(["-n", "50", "-F"]).arg(&log).status() {
                Ok(status) => Ok(status.code().unwrap_or(1)),
                Err(e) => Err(ServiceError::Run(format!("tail -F {}", log.display()), e)),
            };
        }
        ServiceAction::Status => {
            match state() {
                Some((true, pid)) => println!("The bot runs in the background{}.", pid.map(|p| format!(" (pid {p})")).unwrap_or_default()),
                Some((false, _)) => println!("The bot does not run now (launchd starts it again unless its playthrough is complete)."),
                None => println!("The bot does not run in the background."),
            }
            println!("It {} at login.", if login_path().exists() { "is started" } else { "is not started" });
            match launch::game_pids().first() {
                Some(pid) => println!("The game runs (pid {pid})."),
                None => println!("The game does not run."),
            }
            // (As systemctl answers: 3 for a service that does not run.)
            return Ok(if active() { 0 } else { 3 });
        }
        ServiceAction::Start => {
            if active() {
                println!("The bot plays in the background already.");
            } else {
                let path = definition(state_dir)?;
                unload()?;
                load(&path)?;
                println!("The bot plays in the background. Follow it with: bg3bot service logs");
            }
        }
        ServiceAction::Restart => {
            let path = definition(state_dir)?;
            unload()?;
            load(&path)?;
            println!("The bot was started again.");
        }
        ServiceAction::Stop => {
            if unload()? {
                println!("The bot is stopped until it is started again (or the next login, when it is enabled). The game keeps running: `bg3bot stop` stops it too.");
            } else {
                println!("The bot does not run in the background.");
            }
        }
        ServiceAction::Enable => {
            let path = definition(state_dir)?;
            let text = std::fs::read_to_string(&path).map_err(|e| ServiceError::Write(path.clone(), e))?;
            let login = login_path();
            let copied = login.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&login, text));
            copied.map_err(|e| ServiceError::Write(login.clone(), e))?;
            if !active() {
                unload()?;
                load(&login)?;
            }
            println!("The bot is started now and at every login ({}).", login.display());
        }
        ServiceAction::Disable => {
            unload()?;
            let login = login_path();
            if login.exists() {
                std::fs::remove_file(&login).map_err(|e| ServiceError::Write(login.clone(), e))?;
            }
            println!("The bot is stopped and will not start at login. Start it again with: bg3bot service start");
        }
    }
    Ok(0)
}

/// The words after `bg3bot` for the bot with its default options, keeping its state in `state_dir`.
fn default_words(state_dir: &Path) -> Vec<String> {
    let state_dir = std::path::absolute(state_dir).unwrap_or_else(|_| state_dir.to_path_buf());
    vec!["--log-dir".to_string(), state_dir.to_string_lossy().into_owned(), "run".to_string()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_agent_runs_this_program_with_its_options() {
        let text =
            agent_text(Path::new("/opt/bg3/target/release/bg3bot"), &["--verbose".into(), "run".into(), "--game-dir".into(), "/Games & More/Baldurs Gate 3".into()], Path::new("/state/service.log"));
        for word in ["/opt/bg3/target/release/bg3bot", "--verbose", "run", "--game-dir", "/Games &amp; More/Baldurs Gate 3"] {
            assert!(text.contains(&format!("        <string>{word}</string>\n")), "{word} in {text}");
        }
        assert!(!text.contains('@'), "every place filled in");
        assert!(text.contains("<key>Label</key>\n    <string>bg3bot</string>"));
        // It is started again when it dies, but not once the playthrough is complete, and it leaves the game running.
        assert!(text.contains("<key>SuccessfulExit</key>\n        <false/>") && text.contains("<key>AbandonProcessGroup</key>\n    <true/>"));
        assert_eq!(output_of(&text), Some(PathBuf::from("/state/service.log")));
        // (A comment of XML may hold no two dashes in a row: launchd would refuse the whole file.)
        let comments: Vec<&str> = text.split("<!--").skip(1).filter_map(|c| c.split("-->").next()).collect();
        assert!(!comments.is_empty() && comments.iter().all(|c| !c.contains("--")));
    }

    #[test]
    fn the_agent_s_state_is_read_from_what_launchd_prints() {
        let printed = "gui/501/bg3bot = {\n\tactive count = 1\n\tpath = /Users/x/bg3bot.plist\n\tstate = running\n\n\tprogram = /opt/bg3bot\n\tpid = 4242\n}\n";
        assert_eq!(parse_state(printed), (true, Some(4242)));
        assert_eq!(parse_state("gui/501/bg3bot = {\n\tstate = not running\n}\n"), (false, None));
    }

    #[test]
    fn the_program_run_is_the_one_staged_in_the_state_folder() {
        let dir = std::env::temp_dir().join(format!("bg3bot-stage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // A copy is made, left alone when the bytes are the same, and made again by a file put in place when they differ.
        let (from, to) = (dir.join("from"), dir.join("to"));
        std::fs::write(&from, b"one").unwrap();
        assert!(copy_if_changed(&from, &to).unwrap());
        assert!(!copy_if_changed(&from, &to).unwrap());
        std::fs::write(&from, b"two").unwrap();
        assert!(copy_if_changed(&from, &to).unwrap());
        assert_eq!(std::fs::read(&to).unwrap(), b"two");
        assert!(!dir.join("to.new").exists());
        // A definition kept by an earlier bot is made to run the copy, its options as they were.
        let plist = dir.join("bg3bot.plist");
        std::fs::write(&plist, agent_text(Path::new("/Users/x/Documents/bg3/target/release/bg3bot"), &["--verbose".into(), "run".into()], Path::new("/s/service.log"))).unwrap();
        point_at(&plist, Path::new("/Users/x/Library/Application Support/bg3bot/bin/bg3bot")).unwrap();
        let text = std::fs::read_to_string(&plist).unwrap();
        assert!(text.contains("        <string>/Users/x/Library/Application Support/bg3bot/bin/bg3bot</string>\n        <string>--verbose</string>\n        <string>run</string>"), "{text}");
        assert!(!text.contains("Documents"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_definition_is_kept_with_the_bot_s_state_and_for_every_login() {
        assert_eq!(agent_path(Path::new("/state")), Path::new("/state/bg3bot.plist"));
        assert!(login_path().ends_with("Library/LaunchAgents/bg3bot.plist"));
        assert_eq!(default_words(Path::new("/state")), ["--log-dir", "/state", "run"]);
    }
}
