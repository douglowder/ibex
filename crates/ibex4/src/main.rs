//! `ibex4 build app.mjs -o app`: compiles a whole JavaScript program to one native executable.
//!
//! Two commands build what it needs: `cargo build --release` and `cargo build --profile rt -p ibex4-rt`.
//!
//! @ref LLP 0038#7-the-compiler — the stages, in order: front, infer, homes, lower, opt, back

mod back;
mod builtins;
mod front;
mod infer;
mod image;
mod ir;
mod layout;
mod lower;
mod opt;
mod pattern;
mod records;
mod rtsig;
mod ty;
mod whole;

/// The property name a number stands for.
pub fn number_name(n: f64) -> String {
    if n == 0.0 {
        return "0".into();
    }
    if n.fract() == 0.0 && n.abs() < 1e21 { format!("{n:.0}") } else { format!("{n}") }
}

/// The runtime library: next to this program, or where its own profile puts it.
fn runtime() -> Result<std::path::PathBuf, String> {
    if let Some(p) = std::env::var_os("IBEX4_RT") {
        return Ok(p.into());
    }
    let here = std::env::current_exe().unwrap().with_file_name("libibex4_rt.a");
    let own = here.parent().unwrap().with_file_name("rt").join("libibex4_rt.a");
    let missing = "the runtime library isn't built yet: run `cargo build --profile rt -p ibex4-rt` in crates/ibex4";
    [here, own].into_iter().find(|p| p.exists()).ok_or(missing.into())
}

fn build(file: &str, out: Option<&str>, dump: Option<&str>, front: Option<&str>, opt: opt::Opt, check: bool) -> Result<(), String> {
    let src = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    let p = front::run(file, &src)?;
    if let Some(name) = front {
        for f in p.fns.iter().filter(|f| name.is_empty() || f.name == name) {
            println!("{}", f.dump(&|x| p.atoms.get(x)));
        }
    }
    let a = infer::run(p)?;
    if let Some(name) = front {
        for (i, f) in a.p.fns.iter().enumerate().filter(|(i, f)| a.fns[*i].reached && f.name == name) {
            for b in f.rpo() {
                println!("b{b}: {}", if a.fns[i].live[b as usize] { "" } else { "dead" });
                f.b(b).insts.iter().for_each(|&v| println!("    v{v}: {:?}", a.fns[i].vals[v as usize]));
            }
        }
    }
    ty::DOUBLES.store(check, std::sync::atomic::Ordering::Relaxed);
    let l = layout::Layout::new(&a);
    let mut im = image::Image::default();
    let mut fns = lower::run(&a, &l, &mut im, opt.on("patterns"), check)?;
    opt.run(&a, &im, &mut fns);
    if let Some(name) = dump {
        for f in fns.iter().flatten().filter(|f| name.is_empty() || f.name == name) {
            println!("{}", f.dump(&|x| a.p.atoms.get(x)));
        }
    }
    let Some(out) = out else { return Ok(()) };
    let rt = runtime()?;
    let obj = back::build(&a, &l, &mut im, fns, !opt.on("reach"));
    let o = format!("{out}.o");
    std::fs::write(&o, obj).map_err(|e| format!("{o}: {e}"))?;
    let r = std::process::Command::new("cc").args(["-arch", "arm64", "-Wl,-dead_strip", "-o", out, &o]).arg(rt).output();
    let r = r.map_err(|e| format!("can't run the linker: {e}"))?;
    if std::env::var_os("IBEX4_KEEP").is_none() {
        let _ = std::fs::remove_file(&o);
    }
    if r.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&r.stderr).into_owned()) }
}

const USAGE: &str = "usage: ibex4 build app.mjs -o app [--off=pass,...] [--front[=function]] [--dump[=function]] [--trace=function] [--check]";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mut file, mut out, mut dump, mut front, mut trace, mut off, mut check) = (None, None, None, None, None, String::new(), false);
    let mut it = args.iter().skip(1);
    while let Some(x) = it.next() {
        match x.as_str() {
            "-o" => out = it.next().cloned(),
            "--dump" => dump = Some(String::new()),
            x if x.starts_with("--dump=") => dump = Some(x[7..].to_string()),
            "--front" => front = Some(String::new()),
            x if x.starts_with("--front=") => front = Some(x[8..].to_string()),
            "--check" => check = true,
            x if x.starts_with("--trace=") => trace = Some(x[8..].to_string()),
            x if x.starts_with("--off=") => off = x[6..].to_string(),
            x => file = Some(x.to_string()),
        }
    }
    let asked = [&out, &dump, &front, &trace].iter().any(|x| x.is_some());
    let (Some("build"), Some(file), true) = (args.first().map(|s| s.as_str()), file, asked) else {
        eprintln!("{USAGE}");
        std::process::exit(2);
    };
    let mut opt = opt::Opt::new(&off).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(2);
    });
    opt.trace = trace;
    // Deeply nested source needs a deep stack.
    let run = move || build(&file, out.as_deref(), dump.as_deref(), front.as_deref(), opt, check);
    if let Err(e) = std::thread::Builder::new().stack_size(1 << 30).spawn(run).unwrap().join().unwrap() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
