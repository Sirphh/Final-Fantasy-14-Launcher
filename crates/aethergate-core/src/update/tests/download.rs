use super::*;
use crate::update::download::{open_package, receive, remove_unfinished};
use std::{io::Write, time::Duration};

/// A connection that breaks after its last byte.
struct Unreliable<'a>(&'a [u8]);
impl Read for Unreliable<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.0.is_empty() {
            return Err(io::Error::other("connection reset"));
        }
        self.0.read(buffer)
    }
}

const NO_PAUSE: [Duration; 3] = [Duration::ZERO; 3];

#[test]
fn an_interrupted_download_continues_where_it_stopped() {
    let package: Vec<u8> = (0..200_000_u32).map(|n| (n % 251) as u8).collect();
    let size = package.len() as u64;
    // Far more interruptions than attempts. Every one of them made some progress.
    let mut offsets = Vec::new();
    let mut file = Vec::new();
    let mut last = 0;
    let hash = receive(
        size,
        &mut file,
        |offset| {
            offsets.push(offset);
            let rest = &package[offset as usize..];
            Ok(Unreliable(&rest[..rest.len().min(17_000)]))
        },
        |progress| {
            last = progress.bytes;
            true
        },
        &NO_PAUSE,
    )
    .unwrap();
    assert_eq!(offsets, (0..12).map(|n| n * 17_000).collect::<Vec<_>>());
    assert_eq!((last, &file), (size, &package));
    assert_eq!(hash, <[u8; 32]>::from(Sha256::digest(&package)));
}

#[test]
fn a_download_gives_up_without_progress_and_stops_on_request() {
    let mut opened = 0;
    let mut run = |report: &mut dyn FnMut(Progress) -> bool| {
        opened = 0;
        receive(
            10,
            &mut Vec::new(),
            |offset| {
                opened += 1;
                match offset {
                    0 => Ok(Unreliable(b"half!")),
                    _ => Err("offline".into()),
                }
            },
            report,
            &NO_PAUSE,
        )
        .unwrap_err()
    };
    assert!(run(&mut |_| true).contains("Check your connection"));
    // While it waits for the connection, the player can still stop it.
    assert!(run(&mut |progress| progress.bytes == 0).contains("cancelled"));
    assert_eq!(opened, 1);

    let mut too_long = |_| Ok(&b"more than ten bytes"[..]);
    let error = receive(10, &mut Vec::new(), &mut too_long, |_| true, &NO_PAUSE).unwrap_err();
    assert!(error.contains("exceeded"));
    let offline = |_| Err::<&[u8], _>("offline".into());
    assert_eq!(
        receive(10, &mut Vec::new(), offline, |_| true, &NO_PAUSE),
        Err("offline".into())
    );
}

#[test]
fn only_the_requested_rest_of_a_package_is_accepted() {
    use std::{io::BufRead, net::TcpListener, thread};

    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let asset = Asset {
        name: "package".into(),
        size: 10,
        browser_download_url: format!("http://{}/", server.local_addr().unwrap())
            .parse()
            .unwrap(),
        state: "uploaded".into(),
    };
    let whole = "200 OK\r\nContent-Length: 10\r\n\r\n0123456789";
    let answers = [
        (0, whole, Some("0123456789")),
        (0, "200 OK\r\nContent-Length: 4\r\n\r\n0123", None),
        (
            6,
            "206 Partial Content\r\nContent-Range: bytes 6-9/10\r\nContent-Length: 4\r\n\r\n6789",
            Some("6789"),
        ),
        // Another part, another file, and a server that starts over.
        (
            6,
            "206 Partial Content\r\nContent-Range: bytes 5-9/10\r\nContent-Length: 5\r\n\r\n56789",
            None,
        ),
        (
            6,
            "206 Partial Content\r\nContent-Range: bytes 6-9/12\r\nContent-Length: 4\r\n\r\n6789",
            None,
        ),
        (6, whole, None),
    ];
    let requests = thread::spawn(move || {
        answers.map(|(_, answer, _)| {
            let mut stream = io::BufReader::new(server.accept().unwrap().0);
            let mut range = None;
            loop {
                let mut line = String::new();
                stream.read_line(&mut line).unwrap();
                let line = line.trim_end().to_ascii_lowercase();
                if let Some(value) = line.strip_prefix("range: ") {
                    range = Some(value.to_owned());
                }
                if line.is_empty() {
                    break;
                }
            }
            let answer = format!(
                "HTTP/1.1 {}",
                answer.replacen("\r\n", "\r\nConnection: close\r\n", 1)
            );
            stream.get_mut().write_all(answer.as_bytes()).unwrap();
            range
        })
    });
    let client = Client::new();
    for (offset, answer, expected) in answers {
        let body = open_package(&client, &asset, offset)
            .ok()
            .map(|response| response.text().unwrap());
        assert_eq!(body.as_deref(), expected, "{answer}");
    }
    let from_six = Some("bytes=6-".to_owned());
    assert_eq!(
        requests.join().unwrap(),
        [
            None,
            None,
            from_six.clone(),
            from_six.clone(),
            from_six.clone(),
            from_six
        ]
    );
}

#[test]
fn only_abandoned_downloads_are_removed() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path();
    let image = fake_image(folder);
    let make = |name: &str, file: &str| {
        let directory = folder.join(name);
        fs::create_dir(&directory).unwrap();
        fs::write(directory.join(file), "data").unwrap();
        directory
    };
    let abandoned = make(".aethergate-update-abandoned", UNFINISHED);
    let backup = make(".aethergate-update-backup", BACKUP);
    let unrelated = make("Downloads", UNFINISHED);
    let shared = make(".aethergate-update-shared", UNFINISHED);
    fs::write(shared.join("notes.txt"), "mine").unwrap();
    let link = folder.join(".aethergate-update-link");
    std::os::unix::fs::symlink(&unrelated, &link).unwrap();
    // Another launcher downloads, and a third one waits for the player's decision.
    let active = Staging::new(folder).unwrap();
    // Nobody else may swap the file between its check and its use.
    assert_eq!(fs::metadata(active.path()).unwrap().mode() & 0o777, 0o700);
    fs::write(active.path().join(UNFINISHED), "half").unwrap();
    let ready = stage(image.clone(), UPDATED);

    remove_unfinished(&image.path);
    assert!(!abandoned.exists());
    for kept in [
        backup.join(BACKUP),
        unrelated.join(UNFINISHED),
        shared.join("notes.txt"),
        link,
        active.path().join(UNFINISHED),
    ] {
        assert!(kept.exists(), "{}", kept.display());
    }
    let first = ready.install().unwrap();
    remove_unfinished(&image.path);
    assert_eq!(fs::read(first).unwrap(), ORIGINAL);
    assert_eq!(fs::read(&image.path).unwrap(), UPDATED);

    // The lock normally ends with its process. Closing the handle is not enough here,
    // because a program that another test starts can still hold a copy of it.
    let Staging { directory, _lock } = active;
    let directory = directory.keep();
    _lock.unlock().unwrap();
    remove_unfinished(&image.path);
    assert!(!directory.exists());
}

#[test]
fn filesystems_without_an_exchange_swap_through_a_link() {
    let root = tempfile::tempdir().unwrap();
    let [stage, target] =
        ["previous.AppImage", "Aethergate.AppImage"].map(|name| root.path().join(name));
    fs::write(&stage, UPDATED).unwrap();
    fs::write(&target, ORIGINAL).unwrap();
    for (staged, current) in [(ORIGINAL, UPDATED), (UPDATED, ORIGINAL)] {
        exchange_by_link(&stage, &target).unwrap();
        assert_eq!(fs::read(&stage).unwrap(), staged);
        assert_eq!(fs::read(&target).unwrap(), current);
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 2);
    }
    fs::remove_file(&stage).unwrap();
    assert!(exchange_by_link(&stage, &target).is_err());
    assert_eq!(fs::read(&target).unwrap(), ORIGINAL);
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
}
