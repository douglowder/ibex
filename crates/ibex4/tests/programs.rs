//! Every program here has to do what it does under Node: compiled as usual, with a collector that runs at every chance,
//! with every optimization off, and with every type checked while it runs.
//! @ref LLP 0038#12-correctness — several builds of each program have to agree

use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

/// How a program is built and run: a name, the compiler's flags, and `IBEX4_STRESS`. Collecting comes with a small
/// stack, so that code that is out of stack is tested as well.
const WAYS: [(&str, &[&str], &str); 5] = [
    ("as usual", &[], ""),
    ("collecting at every allocation", &[], "1"),
    ("checking the heap", &[], "2"),
    ("without optimizations", &["--off=all"], ""),
    ("checking types", &["--check"], ""),
];
/// Collecting at every allocation is slow, and the machine may be busy.
const PATIENCE: Duration = Duration::from_secs(180);

struct Ran {
    status: Option<ExitStatus>,
    out: String,
    err: String,
}

/// Runs a command to its end, or kills it when it takes too long. Its output goes to files next to `at`.
fn run(c: &mut Command, at: &Path) -> Ran {
    let [out, err] = ["out", "err"].map(|x| at.with_extension(x));
    let to = |p: &PathBuf| Stdio::from(fs::File::create(p).unwrap());
    let mut child = c.stdin(Stdio::null()).stdout(to(&out)).stderr(to(&err)).spawn().unwrap_or_else(|e| panic!("{c:?}: {e}"));
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break Some(s);
        }
        if start.elapsed() > PATIENCE {
            child.kill().unwrap();
            child.wait().unwrap();
            break None;
        }
        thread::sleep(Duration::from_millis(2));
    };
    let [out, err] = [out, err].map(|p| String::from_utf8_lossy(&fs::read(p).unwrap()).into_owned());
    Ran { status, out, err }
}

/// Node itself. What the shell finds first may only start it, and killing that would leave Node running.
fn node() -> &'static Path {
    static NODE: OnceLock<PathBuf> = OnceLock::new();
    NODE.get_or_init(|| {
        let out = Command::new("node").args(["-p", "process.execPath"]).output().expect("these tests need Node");
        String::from_utf8(out.stdout).unwrap().trim().into()
    })
}
/// A folder for this test, once the runtime that programs are linked with has been built.
fn folder(name: &str) -> PathBuf {
    static BUILT: OnceLock<()> = OnceLock::new();
    BUILT.get_or_init(|| {
        let target = Path::new(env!("CARGO_BIN_EXE_ibex4")).parent().unwrap();
        let profile = target.file_name().unwrap().to_str().unwrap();
        let profile = if profile == "debug" { "dev" } else { profile };
        let mut c = Command::new(env::var("CARGO").unwrap_or("cargo".into()));
        c.args(["build", "-q", "-p", "ibex4-rt", "--profile", profile, "--target-dir"]).arg(target.parent().unwrap());
        assert!(c.current_dir(env!("CARGO_MANIFEST_DIR")).status().unwrap().success(), "the runtime doesn't build");
    });
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::create_dir_all(&dir).unwrap();
    dir
}
/// A program can ask for flags in its first line.
fn build(source: &Path, flags: &[&str], to: &Path) -> Result<(), String> {
    let text = fs::read_to_string(source).unwrap();
    let more = text.lines().next().and_then(|l| l.strip_prefix("// with: ")).unwrap_or("").split_whitespace();
    let r = run(Command::new(env!("CARGO_BIN_EXE_ibex4")).arg("build").arg(source).arg("-o").arg(to).args(flags).args(more), to);
    if r.status.is_some_and(|s| s.success()) { Ok(()) } else { Err(r.err) }
}

/// The parts of a file that holds many programs, each with what the line before it says.
fn parts(file: &str) -> Vec<(String, String)> {
    let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(file)).unwrap();
    let split = |p: &str| p.split_once('\n').map(|(a, b)| (a.to_string(), b.to_string())).unwrap();
    text.split("\n// ---- ").skip(1).map(split).collect()
}

/// Does something for each item, on all processors, and collects what goes wrong.
fn each<T: Sync>(items: &[T], f: impl Fn(&T) -> Vec<String> + Sync) {
    let (next, wrong) = (AtomicUsize::new(0), Mutex::new(vec![]));
    thread::scope(|s| {
        for _ in 0..thread::available_parallelism().map_or(4, |n| n.get()) {
            s.spawn(|| {
                while let Some(x) = items.get(next.fetch_add(1, Relaxed)) {
                    let w = f(x);
                    wrong.lock().unwrap().extend(w);
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// Compares a program with Node, in every way.
fn compare(source: &Path, dir: &Path) -> Vec<String> {
    let name = source.file_stem().unwrap().to_str().unwrap();
    let at = dir.join(name);
    let want = run(Command::new(node()).arg(source), &dir.join(format!("{name}-node")));
    let mut wrong = vec![];
    let mut built = None;
    for (way, flags, stress) in WAYS {
        if built != Some(flags) {
            if let Err(e) = build(source, flags, &at) {
                wrong.push(format!("{name} {way}: doesn't build\n{e}"));
                continue;
            }
            built = Some(flags);
        }
        // Every collection looks at the whole stack, so stressed programs get a small one.
        let stack = match (stress, name) {
            ("", _) => "",
            (_, "overflow") => "ulimit -s 512; ",
            _ => "ulimit -s 1024; ",
        };
        let mut c = Command::new("sh");
        c.arg("-c").arg(format!("{stack}exec \"$0\"")).arg(&at);
        let got = run(c.env("IBEX4_STRESS", stress), &at);
        if got.out == want.out && got.status == want.status {
            continue;
        }
        let line = got.out.lines().zip(want.out.lines()).position(|(a, b)| a != b).unwrap_or(got.out.lines().count().min(want.out.lines().count()));
        let show = |t: &str| t.lines().nth(line).unwrap_or("(nothing)").chars().take(200).collect::<String>();
        let end = |r: &Ran| r.status.map_or("took too long".into(), |s| s.to_string());
        wrong.push(format!("{name} {way}: line {}\n  Node:  {} ({})\n  Ibex4: {} ({}) {}", line + 1, show(&want.out), end(&want), show(&got.out), end(&got), got.err.trim()));
    }
    wrong
}

#[test]
fn programs_do_what_they_do_under_node() {
    let dir = folder("programs");
    let only = env::var("ONLY").unwrap_or_default();
    let all = fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs")).unwrap().map(|f| f.unwrap().path());
    let mut all: Vec<PathBuf> = all.filter(|p| p.extension().is_some_and(|x| x == "mjs") && p.to_str().unwrap().contains(&only)).collect();
    all.sort();
    each(&all, |p| compare(p, &dir));
}

#[test]
fn what_once_went_wrong() {
    let dir = folder("found");
    each(&parts("found.mjs"), |(name, text)| {
        let source = dir.join(format!("{name}.mjs"));
        fs::write(&source, text).unwrap();
        compare(&source, &dir)
    });
}

#[test]
fn refused_rather_than_wrong() {
    let dir = folder("refused");
    let all: Vec<_> = parts("refused.mjs").into_iter().enumerate().collect();
    each(&all, |(i, (want, text))| {
        let (source, at) = (dir.join(format!("{i}.mjs")), dir.join(i.to_string()));
        fs::write(&source, text).unwrap();
        let (ok, err) = match build(&source, &[], &at) {
            Err(e) => (false, e),
            Ok(()) => {
                let r = run(&mut Command::new(&at), &at);
                (r.status.is_some_and(|s| s.success()), r.err)
            }
        };
        if ok || !err.contains(want.as_str()) { vec![format!("{i}: {want}\n  got: {err}")] } else { vec![] }
    });
}
