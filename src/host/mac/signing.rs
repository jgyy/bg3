//! A name for the bot's program that outlives a rebuild, so that the system's questions are answered once.
//!
//! macOS keeps what it has allowed a program (to read the Documents folder, where the game keeps its settings and saves)
//! by the program's code signature. A program the linker signs only for itself (ad hoc) is known by the hash of its code:
//! every rebuild is a stranger, and asks again, with the bot and the game waiting on the answer. Signed with a
//! certificate made for this alone, the program is known by that certificate ("identifier bg3bot and certificate leaf
//! = H...") whatever its code, and what was allowed once holds for every build after.
//!
//! The certificate and its key live in a keychain of their own in the state folder (`signing.keychain-db`: the user's
//! keychains are left alone), made the first time it is asked for with the system's own `openssl` and `security`, and
//! opened to `codesign` so that signing asks nothing (a rebuild is signed again with the same certificate). The key signs this program and nothing else. Where any of it fails
//! the program is run as it is (and asks as it did): the failure is told and never stops the bot.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The certificate's name (what `codesign --sign` is given).
const NAME: &str = "bg3bot local code signing";
/// The identifier the signature gives the program (the system's allowances name it).
const IDENTIFIER: &str = "bg3bot";
/// The keychain's password: it holds one key of this program's own making, and lives in the state folder.
const PASSWORD: &str = "bg3bot";
/// How long a tool of the system is given before it is taken to wait on a question nobody sees.
const PATIENCE: Duration = Duration::from_secs(60);
/// The certificate's request: a leaf that may sign code and nothing else, good for ten years.
const REQUEST: &str = "[req]\ndistinguished_name=dn\nx509_extensions=ext\nprompt=no\n[dn]\nCN=bg3bot local code signing\n[ext]\nbasicConstraints=critical,CA:false\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=critical,codeSigning\n";

/// Where the keychain is kept.
fn keychain(state_dir: &Path) -> PathBuf {
    state_dir.join("signing.keychain-db")
}

/// Runs a tool of the system, which must end well within [`PATIENCE`] and succeed; what it said if not.
fn run(program: &str, args: &[&OsStr]) -> Result<String, String> {
    let name = format!("{program} {}", args.iter().map(|a| a.to_string_lossy()).collect::<Vec<_>>().join(" "));
    let mut child = Command::new(program).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{name}: {e}"))?;
    let began = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if began.elapsed() < PATIENCE => std::thread::sleep(Duration::from_millis(100)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{name}: no answer in {} s", PATIENCE.as_secs()));
            }
            Err(e) => return Err(format!("{name}: {e}")),
        }
    };
    let out = child.wait_with_output().map_err(|e| format!("{name}: {e}"))?;
    let said = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    if status.success() {
        Ok(said)
    } else {
        Err(format!("{name}: {}", said.trim()))
    }
}

/// Runs `security` with `args`.
fn security(args: &[&OsStr]) -> Result<String, String> {
    run("/usr/bin/security", args)
}

/// Whether the keychain holds the certificate's identity.
fn has_identity(keychain: &Path) -> bool {
    security(&["find-identity".as_ref(), "-p".as_ref(), "codesigning".as_ref(), keychain.as_os_str()]).is_ok_and(|said| said.contains(NAME))
}

/// Makes the keychain with a certificate and its key in it, opened to `codesign`.
fn make_identity(state_dir: &Path, keychain: &Path) -> Result<(), String> {
    let work = state_dir.join("signing");
    std::fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    let (request, key, cert, bundle) = (work.join("request.cnf"), work.join("key.pem"), work.join("cert.pem"), work.join("identity.p12"));
    let made = (|| -> Result<(), String> {
        std::fs::write(&request, REQUEST).map_err(|e| format!("{}: {e}", request.display()))?;
        let openssl = "/usr/bin/openssl";
        run(
            openssl,
            &[
                "req".as_ref(),
                "-x509".as_ref(),
                "-newkey".as_ref(),
                "rsa:2048".as_ref(),
                "-nodes".as_ref(),
                "-keyout".as_ref(),
                key.as_os_str(),
                "-out".as_ref(),
                cert.as_os_str(),
                "-days".as_ref(),
                "3650".as_ref(),
                "-config".as_ref(),
                request.as_os_str(),
            ],
        )?;
        let password = format!("pass:{PASSWORD}");
        run(
            openssl,
            &["pkcs12".as_ref(), "-export".as_ref(), "-inkey".as_ref(), key.as_os_str(), "-in".as_ref(), cert.as_os_str(), "-out".as_ref(), bundle.as_os_str(), "-passout".as_ref(), password.as_ref()],
        )?;
        let _ = std::fs::remove_file(keychain);
        security(&["create-keychain".as_ref(), "-p".as_ref(), PASSWORD.as_ref(), keychain.as_os_str()])?;
        security(&["set-keychain-settings".as_ref(), keychain.as_os_str()])?;
        security(&["unlock-keychain".as_ref(), "-p".as_ref(), PASSWORD.as_ref(), keychain.as_os_str()])?;
        security(&["import".as_ref(), bundle.as_os_str(), "-k".as_ref(), keychain.as_os_str(), "-P".as_ref(), PASSWORD.as_ref(), "-T".as_ref(), "/usr/bin/codesign".as_ref()])?;
        // (Without this, signing waits on a question of the system that nobody is there to answer.)
        security(&["set-key-partition-list".as_ref(), "-S".as_ref(), "apple-tool:,apple:,codesign:".as_ref(), "-s".as_ref(), "-k".as_ref(), PASSWORD.as_ref(), keychain.as_os_str()])?;
        Ok(())
    })();
    // (The key lives in the keychain now: the files it was made in are not kept.)
    for file in [&request, &key, &cert, &bundle] {
        let _ = std::fs::remove_file(file);
    }
    let _ = std::fs::remove_dir(&work);
    made
}

/// Signs the program at `exe` with the certificate of the state folder's keychain (made first if there is none).
pub fn sign(state_dir: &Path, exe: &Path) -> Result<(), String> {
    let keychain = keychain(state_dir);
    if !has_identity(&keychain) {
        make_identity(state_dir, &keychain)?;
    }
    security(&["unlock-keychain".as_ref(), "-p".as_ref(), PASSWORD.as_ref(), keychain.as_os_str()])?;
    run("/usr/bin/codesign", &["--force".as_ref(), "--sign".as_ref(), NAME.as_ref(), "--keychain".as_ref(), keychain.as_os_str(), "--identifier".as_ref(), IDENTIFIER.as_ref(), exe.as_os_str()])
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_certificate_may_sign_code_and_nothing_else() {
        assert!(REQUEST.contains(&format!("CN={NAME}")));
        assert!(REQUEST.contains("CA:false") && REQUEST.contains("extendedKeyUsage=critical,codeSigning"));
        assert_eq!(keychain(Path::new("/state")), Path::new("/state/signing.keychain-db"));
    }

    #[test]
    fn a_tool_that_fails_says_what_it_said() {
        assert_eq!(run("/bin/echo", &["a".as_ref(), "b".as_ref()]).unwrap().trim(), "a b");
        assert!(run("/bin/sh", &["-c".as_ref(), "echo no >&2; exit 3".as_ref()]).unwrap_err().contains("no"));
        assert!(run("/nonexistent/tool", &[]).is_err());
    }
}
