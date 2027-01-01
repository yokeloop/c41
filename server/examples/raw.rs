//! A photo as c41 reads and develops it: cargo run --release --example raw -- in.dng out.jpg ['{"exposure":1}']
use c41::{edit::Edit, engine::develop, picture::{Original, fit, write}};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t = std::time::Instant::now();
    let p = Original::read(a[1].as_ref()).ok().expect("a JPEG or a DNG").0;
    let read = t.elapsed();
    let e: Edit = a.get(3).map(|e| serde_json::from_str(e).expect("an edit")).unwrap_or_default();
    let base = fit(&p.plain(), 1600);
    let out = match &p { Original::Jpeg(p) => develop(p, &base, &e, None, 0), Original::Raw(p) => develop(p, &base, &e, None, 0) };
    println!("{}x{}, read in {read:?}, all in {:?}", out.width(), out.height(), t.elapsed());
    write(&out, a[2].as_ref(), 95, None).expect("written");
}
