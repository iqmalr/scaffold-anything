use std::{env, fs, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let [config_path, out_dir] = args.as_slice() else {
        eprintln!("usage: render <config.yaml> <output-dir>");
        return ExitCode::from(2);
    };
    let text = fs::read_to_string(config_path).expect("cannot read the config file");
    let config = match sany_core::parse(&text).and_then(sany_core::resolve) {
        Ok(config) => config,
        Err(issues) => {
            issues.iter().for_each(|i| eprintln!("{i}"));
            return ExitCode::from(2);
        }
    };
    for file in sany_core::generate(&config).expect("render failed") {
        let target = Path::new(out_dir).join(&file.path);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(target, file.content).unwrap();
    }
    ExitCode::SUCCESS
}
