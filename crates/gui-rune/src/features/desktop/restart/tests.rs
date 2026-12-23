use super::*;

#[test]
fn picks_the_file_that_will_still_be_there() {
    let image = Some(OsString::from("/a/VRCX.AppImage"));
    let dir = Some(OsString::from("/tmp/.mount_x"));
    let inside = PathBuf::from("/tmp/.mount_x/usr/bin/vrcx");
    assert_eq!(
        program(inside, image.clone(), dir.clone()),
        PathBuf::from("/a/VRCX.AppImage")
    );
    // Inherited from some other AppImage that started us.
    assert_eq!(
        program("/usr/bin/vrcx".into(), image, dir),
        PathBuf::from("/usr/bin/vrcx")
    );
    assert_eq!(
        program("/usr/bin/vrcx (deleted)".into(), None, None),
        PathBuf::from("/usr/bin/vrcx")
    );
}

#[cfg(unix)]
#[test]
fn waiting_ends_with_the_pipe_or_with_the_limit() {
    use std::os::unix::net::UnixStream;
    let (reader, writer) = UnixStream::pair().unwrap();
    assert!(!closed_within(reader, Duration::from_millis(50)));
    drop(writer);
    let (reader, writer) = UnixStream::pair().unwrap();
    drop(writer);
    assert!(closed_within(reader, Duration::from_secs(5)));
}

/// The real lock, across real processes: a second one is refused while the first
/// holds it, and a replacement waits and then gets it.
#[cfg(target_os = "linux")]
#[test]
fn a_replacement_gets_the_one_instance_lock() {
    const ROLE: &str = "VRCX_0_TEST_ROLE";
    const ID: &str = "VRCX_0_TEST_ID";
    const NAME: &str = "a_replacement_gets_the_one_instance_lock";

    // Letting go of the lock makes Rune start the program again for the launch it turned
    // away. Here that is this test, which would then run, and be started, without end.
    if std::env::var_os("RUNE_INSTANCE_HANDED").is_some() {
        return;
    }

    match std::env::var(ROLE).as_deref() {
        Ok("intruder") => {
            assert!(!rune::single_instance(&std::env::var(ID).unwrap()));
            return;
        }
        Ok("replacement") => {
            await_predecessor();
            assert!(rune::single_instance(&std::env::var(ID).unwrap()));
            return;
        }
        _ => {}
    }
    let id = format!("com.vrcx-0.test{}", std::process::id());
    assert!(rune::single_instance(&id));
    let start = |role: &str| {
        let module = module_path!().split_once("::").unwrap().1;
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args([format!("{module}::{NAME}"), "--exact".into()])
            .env(ROLE, role)
            .env(ID, &id)
            .stdout(Stdio::null());
        command
    };
    assert!(finishes(start("intruder").spawn().unwrap()), "the lock holds nobody out");

    let mut replacement = start("replacement")
        .env(HANDOVER, "1")
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let pipe = replacement.stdin.take();
    rune::release_instance();
    std::thread::sleep(Duration::from_millis(500));
    assert!(replacement.try_wait().unwrap().is_none(), "it did not wait");
    drop(pipe);
    assert!(finishes(replacement), "it did not get the lock");
}

#[cfg(target_os = "linux")]
fn finishes(mut child: std::process::Child) -> bool {
    for _ in 0..200 {
        if let Some(status) = child.try_wait().unwrap() {
            return status.success();
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    false
}
