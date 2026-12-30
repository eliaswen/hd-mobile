//! Release-only BSDIFF40 encoder/decoder, sharing the app's locked dependency.
use std::{env, fs, io};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [mode, source, input, output] = args.as_slice() else {
        return Err("usage: hd-apk-delta <diff|apply> <source.apk> <target.apk|patch.delta> <output>".into());
    };
    let source = fs::read(source)?;
    let input = fs::read(input)?;
    match mode.as_str() {
        "diff" => qbsdiff::Bsdiff::new(&source, &input).compare(io::BufWriter::new(fs::File::create(output)?))?,
        "apply" => qbsdiff::Bspatch::new(&input)?.apply(&source, io::BufWriter::new(fs::File::create(output)?))?,
        _ => return Err("mode must be diff or apply".into()),
    };
    Ok(())
}
