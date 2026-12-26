use super::super::channel::Channel;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

fn scripted_compiler(name: &str, script: &str, limit: Duration) -> (PathBuf, Channel) {
    let folder = std::env::temp_dir().join(format!("nitpicker-{name}-compiler-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let compiler = folder.join("compiler");
    std::fs::write(&compiler, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&compiler, std::fs::Permissions::from_mode(0o755)).unwrap();
    loop {
        match Channel::start_within(limit, &compiler, &folder) {
            Ok(channel) => return (folder, channel),
            Err(error) if error.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => panic!("{error}"),
        }
    }
}

const ANSWER: &str = "printf '\\223\\004\\304\\001m\\304\\0011'";

#[test]
fn waits_on_while_a_compiler_keeps_answering() {
    let script = format!("for beat in 1 2 3 4 5; do sleep 0.4; {ANSWER}; done\nexec sleep 30");
    let (folder, mut channel) = scripted_compiler("busy", &script, Duration::from_millis(1500));
    let answers = channel.request_many("m", &vec![Vec::new(); 5]).unwrap();
    assert_eq!(answers, vec![b"1".to_vec(); 5]);
    assert!(channel.is_usable());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn stops_a_compiler_that_stays_silent_and_says_why() {
    let (folder, mut channel) = scripted_compiler("silent", "exec sleep 30", Duration::from_millis(200));
    let error = channel.request("initialize", b"null").unwrap_err();
    assert_eq!(error, "initialize: the compiler has not answered for 0.2 seconds");
    assert!(!channel.is_usable());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn leaves_an_idle_compiler_running() {
    let (folder, mut channel) =
        scripted_compiler("idle", &format!("{ANSWER}\nexec sleep 30"), Duration::from_millis(200));
    assert_eq!(channel.request("initialize", b"null").unwrap(), b"1");
    std::thread::sleep(Duration::from_millis(500));
    assert!(channel.is_usable());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn stops_a_compiler_that_goes_silent_part_way_through_a_batch() {
    let (folder, mut channel) =
        scripted_compiler("part", &format!("{ANSWER}\nexec sleep 30"), Duration::from_millis(200));
    let error = channel.request_many("m", &vec![Vec::new(); 2]).unwrap_err();
    assert_eq!(error, "m: the compiler has not answered for 0.2 seconds");
    assert!(!channel.is_usable());
    std::fs::remove_dir_all(folder).unwrap();
}
